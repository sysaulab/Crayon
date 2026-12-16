//! Notification-area tray icon and its context menu (Windows + Linux).
//!
//! The tray menu uses `tray-icon`'s re-exported `muda` (a different `muda`
//! version than the window menu bar), so its `MenuEvent` handler is separate
//! from the app's window-menu handler in `menu.rs`.
//!
//! On Linux the tray goes through `libappindicator` (GTK), which needs its own
//! main loop. winit does not run a GTK loop, so `install` spawns a thread that
//! calls `gtk::init()`, builds the icon/menu there, and runs `gtk::main()` —
//! the same pattern as `tray-icon`'s own `winit.rs` example.

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use winit::event_loop::EventLoopProxy;

use crate::i18n::LocaleData;
use crate::menu::UserEvent;

/// A choice made from the tray's context menu (or a left-click on the icon).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayAction {
    ShowHide,
    NewCrayon,
    NewLua,
    Open,
    ImportCram,
    Rename,
    Delete,
    Settings,
    Quit,
}

/// The tray icon, kept alive for the lifetime of the app. On Linux the icon and
/// menu live on the GTK thread instead, so this is empty there.
pub struct Tray {
    #[cfg(target_os = "windows")]
    _icon: TrayIcon,
    #[cfg(target_os = "windows")]
    _menu: Menu,
}

struct TrayLabels {
    show_hide: String,
    new_crayon: String,
    new_lua: String,
    open: String,
    import_cram: String,
    rename: String,
    delete: String,
    settings: String,
    quit: String,
}

fn tray_labels(locale: &LocaleData) -> TrayLabels {
    TrayLabels {
        show_hide: locale.app_text("menu.show_hide"),
        new_crayon: locale.app_text("menu.new_crayon"),
        new_lua: locale.app_text("menu.new_lua"),
        open: locale.app_text("menu.open"),
        import_cram: locale.app_text("menu.import_cram"),
        rename: locale.app_text("menu.rename"),
        delete: locale.app_text("menu.delete"),
        settings: locale.app_text("menu.settings"),
        quit: locale.app_text("menu.quit"),
    }
}

/// Last resort: a solid square so the tray still has something to show.
fn solid_fallback_icon() -> Icon {
    let mut rgba = vec![0u8; 16 * 16 * 4];
    for px in rgba.chunks_exact_mut(4) {
        px.copy_from_slice(&[210, 90, 60, 255]);
    }
    Icon::from_rgba(rgba, 16, 16).expect("tray fallback icon")
}

/// Load the tray icon, preferring `assets/crayon.ico`, then a copy next to the
/// executable, then the compiled-in bytes written to a temp file.
#[cfg(target_os = "windows")]
fn load_icon() -> Icon {
    let embedded: &[u8] = include_bytes!("../assets/crayon.ico");

    let mut candidates: Vec<std::path::PathBuf> = vec![
        std::path::PathBuf::from("assets/crayon.ico"),
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|p| p.join("crayon.ico")))
            .unwrap_or_default(),
    ];
    candidates.dedup();
    for path in candidates {
        if let Ok(icon) = Icon::from_path(&path, None) {
            return icon;
        }
    }

    let tmp = std::env::temp_dir().join("crayon-tray.ico");
    if std::fs::write(&tmp, embedded).is_ok() {
        if let Ok(icon) = Icon::from_path(&tmp, None) {
            return icon;
        }
    }

    solid_fallback_icon()
}

/// Load the tray icon. Linux/libappindicator only accepts RGBA (there is no
/// `Icon::from_path` there), so decode the embedded PNG, then try a copy next to
/// the executable.
#[cfg(target_os = "linux")]
fn load_icon() -> Icon {
    let embedded: &[u8] = include_bytes!("../assets/crayon.png");
    if let Some(icon) = decode_png_icon(embedded) {
        return icon;
    }
    if let Some(path) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|p| p.join("crayon.png")))
    {
        if let Ok(bytes) = std::fs::read(&path) {
            if let Some(icon) = decode_png_icon(&bytes) {
                return icon;
            }
        }
    }
    solid_fallback_icon()
}

/// Decode an 8-bit RGB/RGBA PNG into an RGBA tray icon.
#[cfg(target_os = "linux")]
fn decode_png_icon(bytes: &[u8]) -> Option<Icon> {
    let decoder = png::Decoder::new(bytes);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for px in buf.chunks_exact(3) {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        _ => return None,
    };
    Icon::from_rgba(rgba, info.width, info.height).ok()
}

/// Build the tray menu + icon and register the process-global event handlers.
/// On Windows this runs on the main thread; on Linux it runs on the GTK thread
/// (after `gtk::init()`), so the GTK menu items and app indicator are created
/// on the right thread.
fn build_tray(proxy: EventLoopProxy<UserEvent>, labels: &TrayLabels) -> (TrayIcon, Menu) {
    let menu = Menu::new();

    let show_hide = MenuItem::new(&labels.show_hide, true, None);
    let new_crayon = MenuItem::new(&labels.new_crayon, true, None);
    let new_lua = MenuItem::new(&labels.new_lua, true, None);
    let open = MenuItem::new(&labels.open, true, None);
    let import_cram = MenuItem::new(&labels.import_cram, true, None);
    let rename = MenuItem::new(&labels.rename, true, None);
    let delete = MenuItem::new(&labels.delete, true, None);
    let settings = MenuItem::new(&labels.settings, true, None);
    let quit = MenuItem::new(&labels.quit, true, None);

    menu.append(&show_hide).expect("tray show/hide");
    menu.append(&PredefinedMenuItem::separator())
        .expect("tray sep");
    menu.append_items(&[&new_crayon, &new_lua, &open, &import_cram])
        .expect("tray items");
    menu.append_items(&[&rename, &delete]).expect("tray items");
    menu.append(&PredefinedMenuItem::separator())
        .expect("tray sep");
    menu.append_items(&[&settings, &quit]).expect("tray items");

    let show_hide_id = show_hide.id().clone();
    let new_crayon_id = new_crayon.id().clone();
    let new_lua_id = new_lua.id().clone();
    let open_id = open.id().clone();
    let import_cram_id = import_cram.id().clone();
    let rename_id = rename.id().clone();
    let delete_id = delete.id().clone();
    let settings_id = settings.id().clone();
    let quit_id = quit.id().clone();

    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let action = if event.id == show_hide_id {
            TrayAction::ShowHide
        } else if event.id == new_crayon_id {
            TrayAction::NewCrayon
        } else if event.id == new_lua_id {
            TrayAction::NewLua
        } else if event.id == open_id {
            TrayAction::Open
        } else if event.id == import_cram_id {
            TrayAction::ImportCram
        } else if event.id == rename_id {
            TrayAction::Rename
        } else if event.id == delete_id {
            TrayAction::Delete
        } else if event.id == settings_id {
            TrayAction::Settings
        } else if event.id == quit_id {
            TrayAction::Quit
        } else {
            return;
        };
        let _ = menu_proxy.send_event(UserEvent::Tray(action));
    }));

    let click_proxy = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        // Left-click (release) toggles the window; the context menu is on
        // right-click only (menu_on_left_click = false below).
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            let _ = click_proxy.send_event(UserEvent::Tray(TrayAction::ShowHide));
        }
    }));

    let icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu.clone()))
        .with_icon(load_icon())
        .with_tooltip("Crayon")
        .with_menu_on_left_click(false)
        .build()
        .expect("build tray icon");

    (icon, menu)
}

#[cfg(target_os = "windows")]
pub fn install(proxy: EventLoopProxy<UserEvent>, locale: &LocaleData) -> Tray {
    let labels = tray_labels(locale);
    let (icon, menu) = build_tray(proxy, &labels);
    Tray {
        _icon: icon,
        _menu: menu,
    }
}

#[cfg(target_os = "linux")]
pub fn install(proxy: EventLoopProxy<UserEvent>, locale: &LocaleData) -> Tray {
    let labels = tray_labels(locale);
    // winit does not pump a GTK loop, so run one on its own thread and keep the
    // icon + menu alive there for the lifetime of `gtk::main()`.
    std::thread::spawn(move || {
        gtk::init().expect("failed to initialize GTK for the tray");
        let (icon, menu) = build_tray(proxy, &labels);
        gtk::main();
        drop((icon, menu));
    });
    Tray {}
}
