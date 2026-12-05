use crate::i18n::{self};
use crate::pet_window::PetWindowCommand;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, TrayIconBuilder, TrayIconEvent};
use tauri::AppHandle;
use crate::state::AppSharedState;

mod menu;
mod settings_window;

pub use menu::{start_tray_ui_worker, TrayMenuItems, TrayUiUpdate};
pub use settings_window::{close_settings_window, open_settings_window};

pub const MAIN_TRAY_ID: &str = "main-tray";
pub const SETTINGS_WINDOW_LABEL: &str = "settings";

pub fn build_tray(app: &AppHandle, shared: Arc<AppSharedState>) -> tauri::Result<()> {
    let paused = *shared.paused.lock().unwrap();
    let (lang, pet_cfg) = {
        let cfg = shared.config.lock().unwrap();
        (cfg.language, cfg.pet.clone())
    };
    let labels = AppSharedState::build_tray_menu_labels(
        lang,
        paused,
        pet_cfg.enabled,
        pet_cfg.click_through,
    );
    let init_tooltip = i18n::strings(lang).tray_init_tooltip;

    let item_settings = MenuItem::with_id(app, "settings", labels.settings, true, None::<&str>)?;
    let item_pet_toggle =
        MenuItem::with_id(app, "toggle_pet_visible", labels.pet_toggle, true, None::<&str>)?;
    let item_pet_lock =
        MenuItem::with_id(app, "toggle_pet_lock", labels.pet_lock, true, None::<&str>)?;
    let item_pause = MenuItem::with_id(app, "toggle_pause", labels.pause, true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let item_unavailable = MenuItem::with_id(app, "open_settings_unavailable", "", true, None::<&str>)?;
    let item_quit = MenuItem::with_id(app, "quit", labels.quit, true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &item_settings,
            &item_pet_toggle,
            &item_pet_lock,
            &item_pause,
            &sep,
            &item_quit,
        ],
    )?;

    *shared.menu_items.lock().unwrap() = Some(TrayMenuItems {
        menu: menu.clone(),
        unavailable: item_unavailable.clone(),
        settings: item_settings.clone(),
        pet_toggle: item_pet_toggle.clone(),
        pet_lock: item_pet_lock.clone(),
        pause: item_pause.clone(),
        quit: item_quit.clone(),
    });

    let initial_icon = shared.current_tray_icon();

    let shared_menu = Arc::clone(&shared);
    let shared_click = Arc::clone(&shared);

    TrayIconBuilder::with_id(MAIN_TRAY_ID)
        .icon(initial_icon)
        .tooltip(init_tooltip)
        .menu(&menu)
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event(move |app, event| {
            let id = event.id().as_ref();
            if id == "settings" || id == "open_settings_unavailable" {
                open_settings_window(app, &shared_menu);
            } else if id == "toggle_pet_visible" {
                let mut cur = shared_menu.config.lock().unwrap().pet.clone();
                cur.enabled = !cur.enabled;
                shared_menu.apply_pet_config(cur);
            } else if id == "toggle_pet_lock" {
                let mut cur = shared_menu.config.lock().unwrap().pet.clone();
                cur.click_through = !cur.click_through;
                shared_menu.apply_pet_config(cur);
            } else if id == "toggle_pause" {
                shared_menu.toggle_pause(app);
            } else if id == "quit" {
                shared_menu.send_pet_command(PetWindowCommand::Shutdown);
                app.exit(0);
            }
        })
        .on_tray_icon_event(move |tray, event| {
            if let TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } = event
            {
                open_settings_window(tray.app_handle(), &shared_click);
            }
        })
        .build(app)?;

    Ok(())
}
