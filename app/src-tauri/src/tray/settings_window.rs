use crate::i18n::{self};
use std::sync::Arc;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use super::SETTINGS_WINDOW_LABEL;
use crate::state::AppSharedState;

pub fn open_settings_window(app: &AppHandle, shared: &Arc<AppSharedState>) {
    let title = i18n::strings(shared.current_language()).settings_window_title;
    if let Some(win) = app.get_webview_window(SETTINGS_WINDOW_LABEL) {
        let _ = win.set_title(title);
        let _ = win.show();
        let _ = win.set_focus();
        shared.write_bench_info(app, Some(true));
        return;
    }

    let build_res = WebviewWindowBuilder::new(
        app,
        SETTINGS_WINDOW_LABEL,
        WebviewUrl::App("index.html".into()),
    )
    .title(title)
    .inner_size(920.0, 640.0)
    .min_inner_size(760.0, 540.0)
    .resizable(true)
    .build();

    if let Err(err) = build_res {
        eprintln!("[PulseSprite] Failed to build settings window: {err}");
    } else {
        shared.write_bench_info(app, Some(true));
    }
}

pub fn close_settings_window(app: &AppHandle, _shared: &Arc<AppSharedState>) {
    if let Some(win) = app.get_webview_window(SETTINGS_WINDOW_LABEL) {
        let _ = win.destroy();
    }
}
