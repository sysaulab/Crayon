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
use std::sync::Arc;

use mlua::{Function, Lua, RegistryKey};
use muda::accelerator::Accelerator;
use muda::{
    CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu,
};
use winit::window::Window;

use crate::editor::Language;
use crate::i18n::{fill, LocaleData};
use crate::insert::{self, InsertCommand};
use crate::preferences::PreferencesChange;

/// An event sent to the winit loop so a native menu click wakes it from
/// `ControlFlow::Wait` and reaches Lua between frames.
#[derive(Debug)]
pub enum UserEvent {
    Menu(MenuEvent),
    /// macOS asked the app to reopen after its last window was closed.
    Reopen,
    /// A line arrived on piped stdin.
    Stdin(String),
    /// The native Settings window changed a preference.
    PreferencesChanged(PreferencesChange),
    /// The native Settings window was closed.
    SettingsClosed,
    /// A welcome-window action was chosen.
    Welcome(crate::welcome::WelcomeAction),
    /// The welcome window was closed.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    WelcomeClosed,
    /// The macOS color picker committed an RGB color.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    ColorPicked {
        window_key: u64,
        rgb: [u8; 3],
    },
    /// The macOS color-name palette committed a named color.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    ColorNamePicked {
        window_key: u64,
        name: String,
    },
    /// The macOS color picker closed without inserting.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    ColorPickerClosed,
    /// The macOS color-name palette closed without inserting.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    ColorPaletteClosed,
    /// The macOS `.crapp` editor changed focus, state, or closed.
    #[cfg(target_os = "macos")]
    Crapp(CrappEvent),
    /// A tray-menu item (or a left-click on the tray icon) was chosen
    /// (Windows and Linux).
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    Tray(crate::tray::TrayAction),
}

#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrappEvent {
    Focused,
    Blurred,
    Closed,
    StateChanged { can_save: bool },
}

/// Application-level File menu commands, handled by `App` rather than Lua.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppAction {
    NewCrayon,
    NewLua,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    NewCrapp,
    Open,
    ImportCram,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    ImportFiles,
    ExportCram,
    Save,
    SaveAs,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Share,
    Rename,
    Delete,
    CloseWindow,
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Quit,
    Settings,
    Manual,
    Reference,
    ToggleTelemetry,
    Tutorial,
    SelectAll,
    Find,
    Replace,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    InsertColorPicker,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    InsertColorByName,
}

/// Which built-in menu root is active. The editor shows File/Help; the
/// runner leaves the menu bar to the script's own menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuMode {
    Editor,
    Runner,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuSlot {
    File,
    NewCrayon,
    NewLua,
    NewCrapp,
    Open,
    ImportCram,
    ImportFiles,
    ExportCram,
    Save,
    SaveAs,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Share,
    Rename,
    Delete,
    CloseWindow,
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Quit,
    Settings,
    About,
    Hide,
    HideOthers,
    ShowAll,
    QuitApp,
    Help,
    Manual,
    Reference,
    Telemetry,
    Games,
    Tutorial,
    Edit,
    SelectAll,
    Find,
    Replace,
    Insert,
    ColorPicker,
    ColorByName,
    Language,
    Graphics,
    Sound,
    Animation,
    Others,
}

enum BuiltinHandle {
    Submenu(Submenu),
    Item(MenuItem),
    Predefined(PredefinedMenuItem),
    Check(CheckMenuItem),
}

impl BuiltinHandle {
    fn set_text(&self, text: &str) {
        match self {
            Self::Submenu(menu) => menu.set_text(text),
            Self::Item(item) => item.set_text(text),
            Self::Predefined(item) => item.set_text(text),
            Self::Check(item) => item.set_text(text),
        }
    }

    fn set_checked(&self, on: bool) {
        if let Self::Check(item) = self {
            item.set_checked(on);
        }
    }

    fn set_enabled(&self, enabled: bool) {
        match self {
            Self::Submenu(menu) => menu.set_enabled(enabled),
            Self::Item(item) => item.set_enabled(enabled),
            Self::Check(item) => item.set_enabled(enabled),
            Self::Predefined(_) => {}
        }
    }
}

/// The relabelable menu slot for one Insert API category.
fn category_slot(category: insert::ApiCategory) -> MenuSlot {
    match category {
        insert::ApiCategory::Graphics => MenuSlot::Graphics,
        insert::ApiCategory::Sound => MenuSlot::Sound,
        insert::ApiCategory::Animation => MenuSlot::Animation,
        insert::ApiCategory::Others => MenuSlot::Others,
    }
}

fn builtin_label(slot: MenuSlot, locale: &LocaleData) -> String {
    match slot {
        MenuSlot::File => locale.app_text("menu.file"),
        MenuSlot::NewCrayon => locale.app_text("menu.new_crayon"),
        MenuSlot::NewLua => locale.app_text("menu.new_lua"),
        MenuSlot::NewCrapp => locale.app_text("menu.new_crapp"),
        MenuSlot::Open => locale.app_text("menu.open"),
        MenuSlot::ImportCram => locale.app_text("menu.import_cram"),
        MenuSlot::ImportFiles => locale.app_text("menu.import_files"),
        MenuSlot::ExportCram => locale.app_text("menu.export_cram"),
        MenuSlot::Save => locale.app_text("menu.save"),
        MenuSlot::SaveAs => locale.app_text("menu.save_as"),
        MenuSlot::Share => locale.app_text("menu.share"),
        MenuSlot::Rename => locale.app_text("menu.rename"),
        MenuSlot::Delete => locale.app_text("menu.delete"),
        MenuSlot::CloseWindow => locale.app_text("menu.close_window"),
        MenuSlot::Quit => locale.app_text("menu.quit"),
        MenuSlot::Settings => locale.app_text("menu.settings"),
        MenuSlot::About => fill(&locale.app_text("menu.about"), &[("app", "Crayon")]),
        MenuSlot::Hide => fill(&locale.app_text("menu.hide"), &[("app", "Crayon")]),
        MenuSlot::HideOthers => locale.app_text("menu.hide_others"),
        MenuSlot::ShowAll => locale.app_text("menu.show_all"),
        MenuSlot::QuitApp => fill(&locale.app_text("menu.quit_app"), &[("app", "Crayon")]),
        MenuSlot::Help => locale.app_text("menu.help"),
        MenuSlot::Manual => locale.app_text("menu.manual"),
        MenuSlot::Reference => locale.app_text("menu.reference"),
        MenuSlot::Telemetry => locale.app_text("menu.telemetry"),
        MenuSlot::Games => locale.app_text("menu.games"),
        MenuSlot::Tutorial => locale.app_text("menu.tutorial"),
        MenuSlot::Edit => locale.app_text("menu.edit"),
        MenuSlot::SelectAll => locale.app_text("menu.select_all"),
        MenuSlot::Find => locale.app_text("menu.find"),
        MenuSlot::Replace => locale.app_text("menu.replace"),
        MenuSlot::Insert => locale.app_text("menu.insert"),
        MenuSlot::ColorPicker => locale.app_text("menu.color_picker"),
        MenuSlot::ColorByName => locale.app_text("menu.color_by_name"),
        MenuSlot::Language => locale.app_text("menu.language"),
        MenuSlot::Graphics => locale.app_text(insert::ApiCategory::Graphics.label_key()),
        MenuSlot::Sound => locale.app_text(insert::ApiCategory::Sound.label_key()),
        MenuSlot::Animation => locale.app_text(insert::ApiCategory::Animation.label_key()),
        MenuSlot::Others => locale.app_text(insert::ApiCategory::Others.label_key()),
    }
}

/// Handles to the rebuildable parts of the editor's Insert menu.
#[derive(Clone)]
struct InsertMenus {
    language: Submenu,
    api: [Submenu; 4],
}

/// Owns one menu tree: the app File menu plus the script-created entries below
/// it. Every window has a manager with a unique key; key 0 is the fallback
/// manager used by macOS when no window is open. Attaching a root is separate
/// from building it (see `prepare`/`attach`/`detach`).
///
/// Handles are opaque positive integers handed to Lua.
pub struct MenuManager {
    key: u64,
    editor_root: Option<Menu>,
    runner_root: Option<Menu>,
    mode: MenuMode,
    attached: bool,
    nodes: HashMap<u64, Node>,
    /// Menu ids of clickable items, mapped to their Lua handle.
    callbacks_by_id: HashMap<MenuId, u64>,
    /// Application File-menu items, mapped to their built-in action.
    app_by_id: HashMap<MenuId, AppAction>,
    app_pending: VecDeque<AppAction>,
    /// Insert-menu items, mapped to the text they insert.
    insert_by_id: HashMap<MenuId, InsertCommand>,
    insert_pending: VecDeque<InsertCommand>,
    /// Bundled game menu items, mapped id -> file path.
    games_by_id: HashMap<MenuId, String>,
    games_pending: VecDeque<String>,
    insert_menus: Option<InsertMenus>,
    insert_language: Language,
    insert_locale: Arc<LocaleData>,
    insert_version: u32,
    insert_revision: u64,
    locale: Arc<LocaleData>,
    editor_builtin: Vec<(MenuSlot, BuiltinHandle)>,
    runner_builtin: Vec<(MenuSlot, BuiltinHandle)>,
    /// Remembered Telemetry toggle state, so a lazily-built root starts with
    /// the right checkmark.
    telemetry_checked: bool,
    next_handle: u64,
    pending: VecDeque<MenuId>,
    #[cfg(target_os = "windows")]
    hwnd: Option<isize>,
}

impl MenuManager {
    /// `window` is used on Windows to attach the menu bar; elsewhere it is
    /// ignored. Passing `None` is useful for tests that never create menus.
    pub fn new(window: Option<&Window>, key: u64) -> Self {
        #[cfg(target_os = "windows")]
        let hwnd = window.and_then(window_hwnd);
        #[cfg(not(target_os = "windows"))]
        let _ = window;

        Self {
            key,
            editor_root: None,
            runner_root: None,
            mode: MenuMode::Editor,
            attached: false,
            nodes: HashMap::new(),
            callbacks_by_id: HashMap::new(),
            app_by_id: HashMap::new(),
            app_pending: VecDeque::new(),
            insert_by_id: HashMap::new(),
            insert_pending: VecDeque::new(),
            games_by_id: HashMap::new(),
            games_pending: VecDeque::new(),
            insert_menus: None,
            insert_language: Language::Crayon,
            insert_locale: Arc::new(LocaleData::english()),
            insert_version: crate::lang_spec::DEFAULT_API_VERSION,
            insert_revision: 0,
            locale: Arc::new(LocaleData::english()),
            editor_builtin: Vec::new(),
            runner_builtin: Vec::new(),
            telemetry_checked: false,
            next_handle: 1,
            pending: VecDeque::new(),
            #[cfg(target_os = "windows")]
            hwnd,
        }
    }

    pub fn set_locale(&mut self, locale: Arc<LocaleData>) {
        self.locale = locale;
    }

    /// Sync the Telemetry toggle's checkmark in every built-in root and
    /// remember the state for roots built later.
    pub fn set_telemetry_checked(&mut self, on: bool) {
        self.telemetry_checked = on;
        for (slot, handle) in self.editor_builtin.iter().chain(self.runner_builtin.iter()) {
            if *slot == MenuSlot::Telemetry {
                handle.set_checked(on);
            }
        }
    }

    /// Enable or disable the File menu's Share/Export/Rename/Delete items.
    pub fn set_document_actions_enabled(
        &mut self,
        rename: bool,
        delete: bool,
        share: bool,
        export: bool,
    ) {
        for (slot, handle) in self.editor_builtin.iter() {
            match slot {
                MenuSlot::Share => handle.set_enabled(share),
                MenuSlot::ExportCram => handle.set_enabled(export),
                MenuSlot::Rename => handle.set_enabled(rename),
                MenuSlot::Delete => handle.set_enabled(delete),
                _ => {}
            }
        }
    }

    /// Enable the File items used by the standalone `.crapp` editor. The
    /// Save items also require a valid form.
    pub fn set_crapp_actions_enabled(&mut self, active: bool, can_save: bool) {
        for (slot, handle) in self.editor_builtin.iter() {
            match slot {
                MenuSlot::Save | MenuSlot::SaveAs => {
                    handle.set_enabled(active && can_save);
                }
                MenuSlot::ImportFiles | MenuSlot::CloseWindow => {
                    handle.set_enabled(active);
                }
                _ => {}
            }
        }
    }

    /// Rebuild the translated labels of the built-in File/app menu items.
    pub fn apply_language(&mut self, locale: Arc<LocaleData>) {
        self.locale = locale;
        for (slot, handle) in self.editor_builtin.iter().chain(self.runner_builtin.iter()) {
            handle.set_text(&builtin_label(*slot, &self.locale));
        }
    }

    /// Re-scan the games directory and rebuild the File > Games submenu, so
    /// the menu reflects the current directory contents (non-recursive)
    /// without needing to restart the app.
    pub fn refresh_games(&mut self) {
        if self.editor_root.is_none() {
            return;
        }
        let Some(submenu) = self.editor_builtin.iter().find_map(|(slot, handle)| {
            if *slot != MenuSlot::Games {
                return None;
            }
            match handle {
                BuiltinHandle::Submenu(menu) => Some(menu.clone()),
                _ => None,
            }
        }) else {
            return;
        };
        for _ in 0..submenu.items().len() {
            let _ = submenu.remove_at(0);
        }
        self.games_by_id.clear();
        for (n, (label, path)) in crate::list_games().iter().enumerate() {
            let id = MenuId::new(format!("crayon.w{}.game.{n}", self.key));
            let item = MenuItem::with_id(id.clone(), label, true, None);
            if submenu.append(&item).is_ok() {
                self.games_by_id.insert(id, path.clone());
            }
        }
    }

    /// Switch between the editor menu (File/Help) and the runner menu
    /// (script-created menus only), reattaching the active root if needed.
    pub fn set_mode(&mut self, mode: MenuMode) {
        if self.mode == mode {
            return;
        }
        let attached = self.attached;
        if attached {
            self.detach();
        }
        self.mode = mode;
        if attached {
            if let Err(error) = self.attach() {
                eprintln!("{error}");
            }
        }
    }

    /// Build both menu trees without attaching either to the platform menu bar.
    pub fn prepare(&mut self) -> Result<(), String> {
        self.ensure_editor_root()?;
        self.ensure_runner_root()
    }

    /// Attach this manager's root as the active platform menu bar.
    pub fn attach(&mut self) -> Result<(), String> {
        self.ensure_editor_root()?;
        self.ensure_runner_root()?;
        if self.attached {
            return Ok(());
        }
        let Some(root) = self.current_root() else {
            return Ok(());
        };
        #[cfg(target_os = "macos")]
        root.init_for_nsapp();
        #[cfg(target_os = "windows")]
        {
            let Some(hwnd) = self.hwnd else {
                return Err("menu: the window has no Win32 handle".into());
            };
            // SAFETY: `hwnd` came from winit's live window handle.
            unsafe { root.init_for_hwnd(hwnd) }
                .map_err(|e| format!("could not attach the menu bar: {e}"))?;
        }
        #[cfg(target_os = "linux")]
        let _ = root; // no native window menu bar on Linux
        self.attached = true;
        Ok(())
    }

    /// Detach only if this manager is the currently attached one.
    pub fn detach(&mut self) {
        if !self.attached {
            return;
        }
        if let Some(root) = self.current_root() {
            #[cfg(target_os = "macos")]
            root.remove_for_nsapp();
            #[cfg(target_os = "windows")]
            if let Some(hwnd) = self.hwnd {
                // SAFETY: detach runs while the window still exists.
                let _ = unsafe { root.remove_for_hwnd(hwnd) };
            }
            #[cfg(target_os = "linux")]
            let _ = root; // no native window menu bar on Linux
        }
        self.attached = false;
    }

    fn current_root(&self) -> Option<&Menu> {
        match self.mode {
            MenuMode::Editor => self.editor_root.as_ref(),
            MenuMode::Runner => self.runner_root.as_ref(),
        }
    }

    fn ensure_editor_root(&mut self) -> Result<(), String> {
        if self.editor_root.is_some() {
            return Ok(());
        }

        let root = Menu::new();

        #[cfg(target_os = "macos")]
        {
            // `init_for_nsapp` replaces the application menu, so keep the
            // standard app menu (About/Hide/Quit) that macOS users expect.
            add_macos_app_menu(
                &root,
                &mut self.app_by_id,
                self.key,
                &self.locale,
                &mut self.editor_builtin,
                self.telemetry_checked,
            )
            .map_err(|e| format!("could not create the application menu: {e}"))?;
        }

        let games = crate::list_games();
        add_app_file_menu(
            &root,
            &mut self.app_by_id,
            &mut self.games_by_id,
            &games,
            self.key,
            self.key != 0,
            &self.locale,
            &mut self.editor_builtin,
        )
        .map_err(|e| format!("could not create the File menu: {e}"))?;

        if self.key != 0 {
            add_edit_menu(
                &root,
                &mut self.app_by_id,
                self.key,
                &self.locale,
                &mut self.editor_builtin,
            )
            .map_err(|e| format!("could not create the Edit menu: {e}"))?;
            self.build_insert_menu(&root)
                .map_err(|e| format!("could not create the Insert menu: {e}"))?;
        } else {
            add_standard_edit_menu(&root, &self.locale, &mut self.editor_builtin)
                .map_err(|e| format!("could not create the Edit menu: {e}"))?;
        }

        add_help_menu(
            &root,
            &mut self.app_by_id,
            self.key,
            &self.locale,
            &mut self.editor_builtin,
        )
        .map_err(|e| format!("could not create the Help menu: {e}"))?;

        self.editor_root = Some(root);
        Ok(())
    }

    /// Build the editor-only Insert menu (Color Picker/Color by Name on macOS,
    /// then Language and API snippets).
    fn build_insert_menu(&mut self, root: &Menu) -> muda::Result<()> {
        let insert = Submenu::new(self.locale.app_text("menu.insert"), true);
        self.editor_builtin
            .push((MenuSlot::Insert, BuiltinHandle::Submenu(insert.clone())));

        #[cfg(target_os = "macos")]
        {
            let picker_id = MenuId::new(format!("crayon.w{}.insert.picker", self.key));
            let picker = MenuItem::with_id(
                picker_id.clone(),
                self.locale.app_text("menu.color_picker"),
                true,
                None,
            );
            insert.append(&picker)?;
            self.editor_builtin
                .push((MenuSlot::ColorPicker, BuiltinHandle::Item(picker)));
            self.app_by_id
                .insert(picker_id, AppAction::InsertColorPicker);

            let name_id = MenuId::new(format!("crayon.w{}.insert.color_name", self.key));
            let name = MenuItem::with_id(
                name_id.clone(),
                self.locale.app_text("menu.color_by_name"),
                true,
                None,
            );
            insert.append(&name)?;
            self.editor_builtin
                .push((MenuSlot::ColorByName, BuiltinHandle::Item(name)));
            self.app_by_id.insert(name_id, AppAction::InsertColorByName);

            insert.append(&PredefinedMenuItem::separator())?;
        }

        let language = Submenu::new(self.locale.app_text("menu.language"), true);
        self.editor_builtin
            .push((MenuSlot::Language, BuiltinHandle::Submenu(language.clone())));
        insert.append(&language)?;
        let mut api = Vec::with_capacity(insert::API_CATEGORIES.len());
        for category in insert::API_CATEGORIES {
            let submenu = Submenu::new(self.locale.app_text(category.label_key()), true);
            self.editor_builtin.push((
                category_slot(category),
                BuiltinHandle::Submenu(submenu.clone()),
            ));
            insert.append(&submenu)?;
            api.push(submenu);
        }
        let api: [Submenu; 4] = api
            .try_into()
            .unwrap_or_else(|_| unreachable!("four API categories"));
        self.populate_insert_items(&language, &api)?;
        root.append(&insert)?;
        self.insert_menus = Some(InsertMenus { language, api });
        Ok(())
    }

    /// Fill the Language and API category submenus from the current document
    /// context.
    fn populate_insert_items(
        &mut self,
        language_menu: &Submenu,
        api_menus: &[Submenu; 4],
    ) -> muda::Result<()> {
        let language = self.insert_language;
        let locale = self.insert_locale.clone();
        for item in insert::language_items(language) {
            let id = MenuId::new(format!("crayon.w{}.insert.lang.{}", self.key, item.slug()));
            let label = insert::language_label(*item, language, &locale);
            let menu_item = MenuItem::with_id(id.clone(), label, true, None);
            language_menu.append(&menu_item)?;
            self.insert_by_id.insert(id, InsertCommand::Language(*item));
        }

        for (category, api_menu) in insert::API_CATEGORIES.iter().zip(api_menus) {
            let mut text_separator = false;
            for item in insert::category_items(language, *category) {
                if *category == insert::ApiCategory::Others
                    && language == Language::Lua
                    && *item == insert::ApiItem::TextPrintln
                    && !text_separator
                {
                    api_menu.append(&PredefinedMenuItem::separator())?;
                    text_separator = true;
                }
                let id = MenuId::new(format!(
                    "crayon.w{}.insert.{}.{}",
                    self.key,
                    category.slug(),
                    item.slug()
                ));
                let label = insert::api_label(*item, language, &locale);
                let menu_item = MenuItem::with_id(id.clone(), label, true, None);
                api_menu.append(&menu_item)?;
                self.insert_by_id.insert(id, InsertCommand::Api(*item));
            }
        }
        Ok(())
    }

    /// Update the Insert menu items when the document language or its
    /// script locale directive changes. The color items (on macOS) are
    /// unaffected. Returns true when the submenus were rebuilt.
    pub fn set_insert_context(
        &mut self,
        language: Language,
        locale: Arc<LocaleData>,
        version: u32,
        revision: u64,
    ) -> bool {
        if self.insert_language == language
            && self.insert_locale.code == locale.code
            && self.insert_version == version
            && self.insert_revision == revision
        {
            return false;
        }
        self.insert_language = language;
        self.insert_locale = locale;
        self.insert_version = version;
        self.insert_revision = revision;
        let Some(menus) = self.insert_menus.clone() else {
            return false;
        };
        for submenu in std::iter::once(&menus.language).chain(menus.api.iter()) {
            let count = submenu.items().len();
            for _ in 0..count {
                let _ = submenu.remove_at(0);
            }
        }
        self.insert_by_id.retain(|id, _| !id.0.contains(".insert."));
        if let Err(error) = self.populate_insert_items(&menus.language, &menus.api) {
            eprintln!("insert menu: {error}");
        }
        true
    }

    fn ensure_runner_root(&mut self) -> Result<(), String> {
        if self.runner_root.is_some() {
            return Ok(());
        }

        let root = Menu::new();
        #[cfg(target_os = "macos")]
        add_macos_app_menu(
            &root,
            &mut self.app_by_id,
            self.key,
            &self.locale,
            &mut self.runner_builtin,
            self.telemetry_checked,
        )
        .map_err(|e| format!("could not create the application menu: {e}"))?;
        self.runner_root = Some(root);
        Ok(())
    }

    fn menu_id(&self, handle: u64) -> MenuId {
        MenuId::new(format!("crayon.w{}.menu.{handle}", self.key))
    }

    /// Extract the window key from a menu id (`crayon.w{key}.*`).
    pub fn parse_owner(id: &MenuId) -> Option<u64> {
        let rest = id.0.strip_prefix("crayon.w")?;
        let (key, _) = rest.split_once('.')?;
        key.parse().ok()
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
        self.ensure_runner_root()?;

        let handle = self.next_handle;
        let id = self.menu_id(handle);
        let submenu = Submenu::with_id(id, title, true);

        let root = self.runner_root.as_ref().expect("runner root exists");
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
        let id = self.menu_id(handle);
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
        let id = self.menu_id(handle);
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
                        if let Some(root) = &self.runner_root {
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
        self.detach();
        self.editor_root = None;
        self.runner_root = None;
        self.insert_menus = None;
        self.insert_by_id.clear();
        self.insert_pending.clear();
    }

    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
            || !self.app_pending.is_empty()
            || !self.insert_pending.is_empty()
            || !self.games_pending.is_empty()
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
        if let Some(action) = self.app_by_id.get(&event.id).copied() {
            self.app_pending.push_back(action);
        } else if let Some(command) = self.insert_by_id.get(&event.id) {
            self.insert_pending.push_back(command.clone());
        } else if let Some(path) = self.games_by_id.get(&event.id) {
            self.games_pending.push_back(path.clone());
        } else {
            self.pending.push_back(event.id.clone());
        }
    }

    /// Take queued File-menu commands.
    pub fn drain_app_actions(&mut self) -> Vec<AppAction> {
        self.app_pending.drain(..).collect()
    }

    /// Take queued Insert-menu text commands.
    pub fn drain_insert_commands(&mut self) -> Vec<InsertCommand> {
        self.insert_pending.drain(..).collect()
    }

    /// Take queued Games-menu file paths.
    pub fn drain_games(&mut self) -> Vec<String> {
        self.games_pending.drain(..).collect()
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

/// A standard Edit menu for the `.crapp` AppKit window: its text fields need
/// the usual undo/cut/copy/paste shortcuts. Predefined items act on the first
/// responder; they do not edit application data themselves.
fn add_standard_edit_menu(
    root: &Menu,
    locale: &LocaleData,
    builtin: &mut Vec<(MenuSlot, BuiltinHandle)>,
) -> muda::Result<()> {
    let edit = Submenu::new(locale.app_text("menu.edit"), true);
    builtin.push((MenuSlot::Edit, BuiltinHandle::Submenu(edit.clone())));
    for item in [
        PredefinedMenuItem::undo(None),
        PredefinedMenuItem::redo(None),
    ] {
        edit.append(&item)?;
    }
    edit.append(&PredefinedMenuItem::separator())?;
    for item in [
        PredefinedMenuItem::cut(None),
        PredefinedMenuItem::copy(None),
        PredefinedMenuItem::paste(None),
    ] {
        edit.append(&item)?;
    }
    edit.append(&PredefinedMenuItem::separator())?;
    edit.append(&PredefinedMenuItem::select_all(None))?;
    root.append(&edit)
}

/// The editor-only Edit menu: Select All and Find.
fn add_edit_menu(
    root: &Menu,
    app_by_id: &mut HashMap<MenuId, AppAction>,
    key: u64,
    locale: &LocaleData,
    builtin: &mut Vec<(MenuSlot, BuiltinHandle)>,
) -> muda::Result<()> {
    let edit = Submenu::new(locale.app_text("menu.edit"), true);
    builtin.push((MenuSlot::Edit, BuiltinHandle::Submenu(edit.clone())));

    for (slot, slug, accelerator, action) in [
        (
            MenuSlot::SelectAll,
            "select_all",
            "CmdOrCtrl+A",
            AppAction::SelectAll,
        ),
        (MenuSlot::Find, "find", "CmdOrCtrl+F", AppAction::Find),
        (
            MenuSlot::Replace,
            "replace",
            "CmdOrCtrl+Alt+F",
            AppAction::Replace,
        ),
    ] {
        let id = MenuId::new(format!("crayon.w{key}.app.{slug}"));
        let item = MenuItem::with_id(
            id.clone(),
            builtin_label(slot, locale),
            true,
            accelerator.parse::<Accelerator>().ok(),
        );
        edit.append(&item)?;
        builtin.push((slot, BuiltinHandle::Item(item)));
        app_by_id.insert(id, action);
    }
    root.append(&edit)
}

/// A standard Help menu holding the built-in manual and API reference.
fn add_help_menu(
    root: &Menu,
    app_by_id: &mut HashMap<MenuId, AppAction>,
    key: u64,
    locale: &LocaleData,
    builtin: &mut Vec<(MenuSlot, BuiltinHandle)>,
) -> muda::Result<()> {
    let help = Submenu::new(locale.app_text("menu.help"), true);
    builtin.push((MenuSlot::Help, BuiltinHandle::Submenu(help.clone())));
    let id = MenuId::new(format!("crayon.w{key}.app.manual"));
    let item = MenuItem::with_id(id.clone(), locale.app_text("menu.manual"), true, None);
    help.append(&item)?;
    builtin.push((MenuSlot::Manual, BuiltinHandle::Item(item)));
    app_by_id.insert(id, AppAction::Manual);

    let id = MenuId::new(format!("crayon.w{key}.app.reference"));
    let item = MenuItem::with_id(id.clone(), locale.app_text("menu.reference"), true, None);
    help.append(&item)?;
    builtin.push((MenuSlot::Reference, BuiltinHandle::Item(item)));
    app_by_id.insert(id, AppAction::Reference);
    root.append(&help)
}

/// The application's File menu: new, open, save, the bundled Games/Tutorial
/// samples, and close.
#[allow(clippy::too_many_arguments)]
fn add_app_file_menu(
    root: &Menu,
    app_by_id: &mut HashMap<MenuId, AppAction>,
    games_by_id: &mut HashMap<MenuId, String>,
    games: &[(String, String)],
    key: u64,
    document_actions: bool,
    locale: &LocaleData,
    builtin: &mut Vec<(MenuSlot, BuiltinHandle)>,
) -> muda::Result<()> {
    let file = Submenu::new(locale.app_text("menu.file"), true);
    builtin.push((MenuSlot::File, BuiltinHandle::Submenu(file.clone())));

    // New Crayon, New Lua, Open.
    for (slot, slug, accelerator, action, separator_after) in [
        (
            MenuSlot::NewCrayon,
            "new_crayon",
            "CmdOrCtrl+N",
            AppAction::NewCrayon,
            false,
        ),
        (
            MenuSlot::NewLua,
            "new_lua",
            "CmdOrCtrl+Shift+N",
            AppAction::NewLua,
            true,
        ),
    ] {
        let id = MenuId::new(format!("crayon.w{key}.app.{slug}"));
        let item = MenuItem::with_id(
            id.clone(),
            builtin_label(slot, locale),
            true,
            accelerator.parse::<Accelerator>().ok(),
        );
        file.append(&item)?;
        builtin.push((slot, BuiltinHandle::Item(item)));
        app_by_id.insert(id, action);
        if separator_after {
            file.append(&PredefinedMenuItem::separator())?;
        }
    }

    #[cfg(target_os = "macos")]
    {
        let id = MenuId::new(format!("crayon.w{key}.app.new_crapp"));
        let item = MenuItem::with_id(
            id.clone(),
            builtin_label(MenuSlot::NewCrapp, locale),
            true,
            "CmdOrCtrl+Alt+N".parse::<Accelerator>().ok(),
        );
        file.append(&item)?;
        builtin.push((MenuSlot::NewCrapp, BuiltinHandle::Item(item)));
        app_by_id.insert(id, AppAction::NewCrapp);
        file.append(&PredefinedMenuItem::separator())?;
    }

    for (slot, slug, accelerator, action, separator_after) in [
        (
            MenuSlot::Open,
            "open",
            "CmdOrCtrl+O",
            AppAction::Open,
            false,
        ),
        (
            MenuSlot::ImportCram,
            "import_cram",
            "CmdOrCtrl+Shift+O",
            AppAction::ImportCram,
            true,
        ),
    ] {
        let id = MenuId::new(format!("crayon.w{key}.app.{slug}"));
        let item = MenuItem::with_id(
            id.clone(),
            builtin_label(slot, locale),
            true,
            accelerator.parse::<Accelerator>().ok(),
        );
        file.append(&item)?;
        builtin.push((slot, BuiltinHandle::Item(item)));
        app_by_id.insert(id, action);
        if separator_after {
            file.append(&PredefinedMenuItem::separator())?;
        }
    }

    // Tutorial: open the language-localized tutorial script.
    let id = MenuId::new(format!("crayon.w{key}.app.tutorial"));
    let item = MenuItem::with_id(
        id.clone(),
        builtin_label(MenuSlot::Tutorial, locale),
        true,
        None,
    );
    file.append(&item)?;
    builtin.push((MenuSlot::Tutorial, BuiltinHandle::Item(item)));
    app_by_id.insert(id, AppAction::Tutorial);

    // Games: one entry per bundled `.lua` game.
    let games_menu = Submenu::new(locale.app_text("menu.games"), true);
    builtin.push((MenuSlot::Games, BuiltinHandle::Submenu(games_menu.clone())));
    for (n, (label, path)) in games.iter().enumerate() {
        let gid = MenuId::new(format!("crayon.w{key}.game.{n}"));
        let gitem = MenuItem::with_id(gid.clone(), label, true, None);
        games_menu.append(&gitem)?;
        games_by_id.insert(gid, path.clone());
    }
    file.append(&games_menu)?;
    file.append(&PredefinedMenuItem::separator())?;

    if document_actions {
        #[allow(clippy::type_complexity)]
        let mut items: Vec<(MenuSlot, &str, Option<&str>, AppAction, bool, bool)> = vec![
            (
                MenuSlot::Save,
                "save",
                Some("CmdOrCtrl+S"),
                AppAction::Save,
                true,
                false,
            ),
            (
                MenuSlot::SaveAs,
                "save_as",
                Some("CmdOrCtrl+Shift+S"),
                AppAction::SaveAs,
                true,
                false,
            ),
            (
                MenuSlot::ExportCram,
                "export_cram",
                Some("CmdOrCtrl+Shift+E"),
                AppAction::ExportCram,
                false,
                false,
            ),
        ];
        #[cfg(target_os = "macos")]
        items.push((
            MenuSlot::Share,
            "share",
            None,
            AppAction::Share,
            false,
            false,
        ));
        items.extend([
            (
                MenuSlot::Rename,
                "rename",
                None,
                AppAction::Rename,
                false,
                false,
            ),
            (
                MenuSlot::Delete,
                "delete",
                None,
                AppAction::Delete,
                false,
                true,
            ),
            (
                MenuSlot::CloseWindow,
                "close",
                Some("CmdOrCtrl+W"),
                AppAction::CloseWindow,
                true,
                false,
            ),
        ]);

        for (slot, slug, accelerator, action, enabled, separator_after) in items {
            let id = MenuId::new(format!("crayon.w{key}.app.{slug}"));
            let item = MenuItem::with_id(
                id.clone(),
                builtin_label(slot, locale),
                enabled,
                accelerator.and_then(|value| value.parse::<Accelerator>().ok()),
            );
            file.append(&item)?;
            builtin.push((slot, BuiltinHandle::Item(item)));
            app_by_id.insert(id, action);
            if separator_after {
                file.append(&PredefinedMenuItem::separator())?;
            }
        }
    }

    // The key-0 fallback menu also serves the standalone `.crapp` editor,
    // whose AppKit window is not a winit document. These items are enabled
    // only while that window is key.
    #[cfg(target_os = "macos")]
    if !document_actions {
        for (slot, slug, accelerator, action, separator_after) in [
            (
                MenuSlot::Save,
                "save",
                Some("CmdOrCtrl+S"),
                AppAction::Save,
                false,
            ),
            (
                MenuSlot::SaveAs,
                "save_as",
                Some("CmdOrCtrl+Shift+S"),
                AppAction::SaveAs,
                false,
            ),
            (
                MenuSlot::ImportFiles,
                "import_files",
                None,
                AppAction::ImportFiles,
                true,
            ),
            (
                MenuSlot::CloseWindow,
                "close",
                Some("CmdOrCtrl+W"),
                AppAction::CloseWindow,
                false,
            ),
        ] {
            let id = MenuId::new(format!("crayon.w{key}.app.{slug}"));
            let item = MenuItem::with_id(
                id.clone(),
                builtin_label(slot, locale),
                false,
                accelerator.and_then(|value| value.parse::<Accelerator>().ok()),
            );
            file.append(&item)?;
            builtin.push((slot, BuiltinHandle::Item(item)));
            app_by_id.insert(id, action);
            if separator_after {
                file.append(&PredefinedMenuItem::separator())?;
            }
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        file.append(&PredefinedMenuItem::separator())?;

        let settings_id = MenuId::new(format!("crayon.w{key}.app.settings"));
        let settings = MenuItem::with_id(
            settings_id.clone(),
            builtin_label(MenuSlot::Settings, locale),
            true,
            "CmdOrCtrl+,".parse::<Accelerator>().ok(),
        );
        file.append(&settings)?;
        builtin.push((MenuSlot::Settings, BuiltinHandle::Item(settings)));
        app_by_id.insert(settings_id, AppAction::Settings);

        let telemetry_id = MenuId::new(format!("crayon.w{key}.app.telemetry"));
        let telemetry = CheckMenuItem::with_id(
            telemetry_id.clone(),
            builtin_label(MenuSlot::Telemetry, locale),
            true,
            false,
            None,
        );
        file.append(&telemetry)?;
        builtin.push((MenuSlot::Telemetry, BuiltinHandle::Check(telemetry)));
        app_by_id.insert(telemetry_id, AppAction::ToggleTelemetry);

        file.append(&PredefinedMenuItem::separator())?;
        let id = MenuId::new(format!("crayon.w{key}.app.quit"));
        let item = MenuItem::with_id(
            id.clone(),
            builtin_label(MenuSlot::Quit, locale),
            true,
            "CmdOrCtrl+Q".parse::<Accelerator>().ok(),
        );
        file.append(&item)?;
        builtin.push((MenuSlot::Quit, BuiltinHandle::Item(item)));
        app_by_id.insert(id, AppAction::Quit);
    }
    root.append(&file)
}

/// On macOS the first submenu is the application menu. Replacing the default
/// menu bar would otherwise lose About/Hide/Quit (including Cmd+Q).
#[cfg(target_os = "macos")]
fn add_macos_app_menu(
    root: &Menu,
    app_by_id: &mut HashMap<MenuId, AppAction>,
    key: u64,
    locale: &LocaleData,
    builtin: &mut Vec<(MenuSlot, BuiltinHandle)>,
    telemetry: bool,
) -> muda::Result<()> {
    let name = crate::config::WINDOW_TITLE;
    let app = Submenu::new(name, true);
    let about = PredefinedMenuItem::about(
        Some(&fill(&locale.app_text("menu.about"), &[("app", name)])),
        None,
    );
    app.append(&about)?;
    builtin.push((MenuSlot::About, BuiltinHandle::Predefined(about)));
    app.append(&PredefinedMenuItem::separator())?;
    let settings_id = MenuId::new(format!("crayon.w{key}.app.settings"));
    let settings = MenuItem::with_id(
        settings_id.clone(),
        locale.app_text("menu.settings"),
        true,
        "CmdOrCtrl+,".parse::<Accelerator>().ok(),
    );
    app.append(&settings)?;
    builtin.push((MenuSlot::Settings, BuiltinHandle::Item(settings)));
    app_by_id.insert(settings_id, AppAction::Settings);
    let telemetry_id = MenuId::new(format!("crayon.w{key}.app.telemetry"));
    let telemetry = CheckMenuItem::with_id(
        telemetry_id.clone(),
        locale.app_text("menu.telemetry"),
        true,
        telemetry,
        None,
    );
    app.append(&telemetry)?;
    builtin.push((MenuSlot::Telemetry, BuiltinHandle::Check(telemetry)));
    app_by_id.insert(telemetry_id, AppAction::ToggleTelemetry);
    app.append(&PredefinedMenuItem::separator())?;
    let hide =
        PredefinedMenuItem::hide(Some(&fill(&locale.app_text("menu.hide"), &[("app", name)])));
    app.append(&hide)?;
    builtin.push((MenuSlot::Hide, BuiltinHandle::Predefined(hide)));
    let hide_others = PredefinedMenuItem::hide_others(Some(&locale.app_text("menu.hide_others")));
    app.append(&hide_others)?;
    builtin.push((MenuSlot::HideOthers, BuiltinHandle::Predefined(hide_others)));
    let show_all = PredefinedMenuItem::show_all(Some(&locale.app_text("menu.show_all")));
    app.append(&show_all)?;
    builtin.push((MenuSlot::ShowAll, BuiltinHandle::Predefined(show_all)));
    app.append(&PredefinedMenuItem::separator())?;
    let quit_id = MenuId::new(format!("crayon.w{key}.app.quit"));
    let quit = MenuItem::with_id(
        quit_id.clone(),
        fill(&locale.app_text("menu.quit_app"), &[("app", name)]),
        true,
        "CmdOrCtrl+Q".parse::<Accelerator>().ok(),
    );
    app.append(&quit)?;
    builtin.push((MenuSlot::QuitApp, BuiltinHandle::Item(quit)));
    app_by_id.insert(quit_id, AppAction::Quit);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_encode_their_owner() {
        assert_eq!(
            MenuManager::parse_owner(&MenuId::new("crayon.w7.menu.3")),
            Some(7)
        );
        assert_eq!(
            MenuManager::parse_owner(&MenuId::new("crayon.w0.app.open")),
            Some(0)
        );
        assert_eq!(
            MenuManager::parse_owner(&MenuId::new("crayon.menu.3")),
            None
        );
        assert_eq!(MenuManager::parse_owner(&MenuId::new("other")), None);
        assert_eq!(
            MenuManager::parse_owner(&MenuId::new("crayon.w9.insert.lang.loop")),
            Some(9)
        );
    }

    #[test]
    fn russian_builtin_labels() {
        let ru = crate::i18n::LocaleRegistry::embedded()
            .resolve("ru")
            .expect("russian");
        assert_eq!(builtin_label(MenuSlot::File, &ru), "Файл");
        assert_eq!(builtin_label(MenuSlot::Insert, &ru), "Вставка");
        assert_eq!(builtin_label(MenuSlot::Language, &ru), "Язык");
    }

    #[test]
    fn edit_menu_labels_are_localized() {
        let registry = crate::i18n::LocaleRegistry::embedded();
        let en = registry.english();
        assert_eq!(builtin_label(MenuSlot::Edit, &en), "Edit");
        assert_eq!(builtin_label(MenuSlot::SelectAll, &en), "Select All");
        assert_eq!(builtin_label(MenuSlot::Find, &en), "Find…");

        let fr = registry.resolve("fr").expect("french");
        assert_eq!(builtin_label(MenuSlot::Edit, &fr), "Édition");
        assert_eq!(builtin_label(MenuSlot::SelectAll, &fr), "Tout sélectionner");
        assert_eq!(builtin_label(MenuSlot::Find, &fr), "Rechercher…");
    }

    #[test]
    fn rename_and_delete_labels_and_actions_route() {
        let registry = crate::i18n::LocaleRegistry::embedded();
        let en = registry.english();
        assert_eq!(builtin_label(MenuSlot::Rename, &en), "Rename…");
        assert_eq!(builtin_label(MenuSlot::Delete, &en), "Delete…");
        let fr = registry.resolve("fr").expect("french");
        assert_eq!(builtin_label(MenuSlot::Rename, &fr), "Renommer…");
        assert_eq!(builtin_label(MenuSlot::Delete, &fr), "Supprimer…");

        let mut manager = MenuManager::new(None, 5);
        let rename = MenuId::new("crayon.w5.app.rename");
        let delete = MenuId::new("crayon.w5.app.delete");
        manager.app_by_id.insert(rename.clone(), AppAction::Rename);
        manager.app_by_id.insert(delete.clone(), AppAction::Delete);
        manager.queue_event(&MenuEvent { id: rename });
        manager.queue_event(&MenuEvent { id: delete });
        assert_eq!(
            manager.drain_app_actions(),
            vec![AppAction::Rename, AppAction::Delete]
        );
    }

    #[test]
    fn share_label_and_action_route() {
        let registry = crate::i18n::LocaleRegistry::embedded();
        let en = registry.english();
        assert_eq!(builtin_label(MenuSlot::Share, &en), "Share…");
        let fr = registry.resolve("fr").expect("french");
        assert_eq!(builtin_label(MenuSlot::Share, &fr), "Partager…");

        let mut manager = MenuManager::new(None, 5);
        let share = MenuId::new("crayon.w5.app.share");
        manager.app_by_id.insert(share.clone(), AppAction::Share);
        manager.queue_event(&MenuEvent { id: share });
        assert_eq!(manager.drain_app_actions(), vec![AppAction::Share]);
    }

    #[test]
    fn edit_actions_route_to_app_actions() {
        let mut manager = MenuManager::new(None, 5);
        let select = MenuId::new("crayon.w5.app.select_all");
        let find = MenuId::new("crayon.w5.app.find");
        manager
            .app_by_id
            .insert(select.clone(), AppAction::SelectAll);
        manager.app_by_id.insert(find.clone(), AppAction::Find);

        manager.queue_event(&MenuEvent { id: select });
        manager.queue_event(&MenuEvent { id: find });
        assert_eq!(
            manager.drain_app_actions(),
            vec![AppAction::SelectAll, AppAction::Find]
        );
    }

    #[test]
    fn insert_events_route_to_text_commands() {
        let mut manager = MenuManager::new(None, 5);
        let app_id = MenuId::new("crayon.w5.insert.picker");
        let insert_id = MenuId::new("crayon.w5.insert.graphics.circle");
        manager
            .app_by_id
            .insert(app_id.clone(), AppAction::InsertColorPicker);
        manager.insert_by_id.insert(
            insert_id.clone(),
            InsertCommand::Api(crate::insert::ApiItem::Circle),
        );

        manager.queue_event(&MenuEvent { id: app_id });
        assert_eq!(
            manager.drain_app_actions(),
            vec![AppAction::InsertColorPicker]
        );

        manager.queue_event(&MenuEvent {
            id: insert_id.clone(),
        });
        assert!(manager.has_pending());
        let commands = manager.drain_insert_commands();
        assert_eq!(
            commands,
            vec![InsertCommand::Api(crate::insert::ApiItem::Circle)]
        );
        assert!(!manager.has_pending());
    }
}
