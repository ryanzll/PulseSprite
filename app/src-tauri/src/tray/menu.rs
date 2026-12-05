use crate::i18n::{self, AppLanguage};
use crate::pet_window::PetWindowCommand;
use pulsesprite_core::ResolvedVisual;
use pulsesprite_telemetry::TelemetrySnapshot;
use std::sync::mpsc::{self};
use std::sync::Arc;
use std::thread;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::{AppHandle, Manager, Wry};
use super::{MAIN_TRAY_ID, SETTINGS_WINDOW_LABEL};
use crate::state::AppSharedState;

#[derive(Clone)]
pub struct TrayMenuLabels {
    pub settings: &'static str,
    pub pet_toggle: &'static str,
    pub pet_lock: &'static str,
    pub pause: &'static str,
    pub quit: &'static str,
}

#[derive(Clone)]
pub struct TrayMenuItems {
    pub menu: Menu<Wry>,
    pub unavailable: MenuItem<Wry>,
    pub settings: MenuItem<Wry>,
    pub pet_toggle: MenuItem<Wry>,
    pub pet_lock: MenuItem<Wry>,
    pub pause: MenuItem<Wry>,
    pub quit: MenuItem<Wry>,
}

pub enum TrayUiUpdate {
    SetIcon(Image<'static>),
    SetTooltip(String),
    /// `Some(text)` shows the warning item at the top of the menu; `None` removes it.
    SetUnavailableMenu(Option<String>),
    SetPauseText(&'static str),
    SetPetToggleText(&'static str),
    SetPetLockText(&'static str),
    RefreshAllMenuTexts(TrayMenuLabels),
}

impl AppSharedState {
    pub(crate) fn send_ui_update(&self, msg: TrayUiUpdate) {
        let tx = self.ui_tx.lock().unwrap().clone();
        if let Some(tx) = tx {
            let _ = tx.send(msg);
        }
    }

    pub fn dispatch_tray_icon(&self, icon: Image<'static>) {
        self.send_ui_update(TrayUiUpdate::SetIcon(icon));
    }

    pub fn dispatch_tray_tooltip(&self, tip: String) {
        self.send_ui_update(TrayUiUpdate::SetTooltip(tip));
    }

    pub fn dispatch_pause_label(&self, label: &'static str) {
        self.send_ui_update(TrayUiUpdate::SetPauseText(label));
    }

    pub fn dispatch_pet_toggle_label(&self, label: &'static str) {
        self.send_ui_update(TrayUiUpdate::SetPetToggleText(label));
    }

    pub fn dispatch_pet_lock_label(&self, label: &'static str) {
        self.send_ui_update(TrayUiUpdate::SetPetLockText(label));
    }

    pub(crate) fn build_tray_menu_labels(
        lang: AppLanguage,
        paused: bool,
        pet_enabled: bool,
        pet_click_through: bool,
    ) -> TrayMenuLabels {
        let s = i18n::strings(lang);
        TrayMenuLabels {
            settings: s.menu_settings,
            pet_toggle: if pet_enabled { s.menu_pet_hide } else { s.menu_pet_show },
            pet_lock: if pet_click_through { s.menu_pet_lock_on } else { s.menu_pet_lock_off },
            pause: if paused { s.menu_resume } else { s.menu_pause },
            quit: s.menu_quit,
        }
    }

    pub fn refresh_all_tray_texts(&self) {
        let paused = *self.paused.lock().unwrap();
        let (lang, pet_enabled, pet_click_through) = {
            let cfg = self.config.lock().unwrap();
            (cfg.language, cfg.pet.enabled, cfg.pet.click_through)
        };
        let labels = Self::build_tray_menu_labels(lang, paused, pet_enabled, pet_click_through);
        self.send_ui_update(TrayUiUpdate::RefreshAllMenuTexts(labels));
    }

    pub fn format_tooltip(
        &self,
        lang: AppLanguage,
        snap: Option<&TelemetrySnapshot>,
        vis: &ResolvedVisual,
    ) -> String {
        let s = i18n::strings(lang);
        let Some(snap) = snap else {
            return s.tray_init_tooltip.to_string();
        };
        let summary = snap.format_metrics_summary();
        let tail = if self.bench.fixed_visual {
            format!("{} + {:?}@{}/8 @ {:.1}fps", self.bench.state, vis.fill_style, vis.fill_level, self.bench.fps)
        } else {
            i18n::localize_status_desc(lang, &vis.status_desc)
        };
        let mut tip = format!("{} | {} | {}", s.tray_brand, summary, tail);
        let un = self.unavailable.lock().unwrap();
        if !un.is_empty() {
            let names: Vec<String> = un
                .iter()
                .map(|u| i18n::metric_label(lang, &u.metric))
                .collect();
            tip.push_str(&format!(" | ⚠ {}: {}", s.tooltip_unavailable, names.join(", ")));
        }
        tip
    }

    pub fn set_language(&self, app: &AppHandle, lang: AppLanguage) -> AppLanguage {
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.language = lang;
        }
        self.save_config_if_normal();
        self.refresh_all_tray_texts();
        self.send_pet_command(PetWindowCommand::SetLanguage(lang));

        let snap_opt = self.snapshot.lock().unwrap().clone();
        let vis = self.active_visual.lock().unwrap().clone();
        let full_tip = self.format_tooltip(lang, snap_opt.as_ref(), &vis);
        *self.last_tooltip.lock().unwrap() = full_tip.clone();
        self.dispatch_tray_tooltip(full_tip);

        if let Some(win) = app.get_webview_window(SETTINGS_WINDOW_LABEL) {
            let _ = win.set_title(i18n::strings(lang).settings_window_title);
        }
        lang
    }
}

pub fn start_tray_ui_worker(app: AppHandle, shared: Arc<AppSharedState>) {
    let (tx, rx) = mpsc::channel::<TrayUiUpdate>();
    *shared.ui_tx.lock().unwrap() = Some(tx);

    let _ = thread::Builder::new()
        .name("tray-ui-worker".to_string())
        .spawn(move || {
            let mut unavailable_in_menu = false;
            while let Ok(msg) = rx.recv() {
                match msg {
                    TrayUiUpdate::SetIcon(icon) => {
                        if let Some(tray) = app.tray_by_id(MAIN_TRAY_ID) {
                            let _ = tray.set_icon(Some(icon));
                        }
                    }
                    TrayUiUpdate::SetTooltip(tip) => {
                        if let Some(tray) = app.tray_by_id(MAIN_TRAY_ID) {
                            let _ = tray.set_tooltip(Some(&tip));
                        }
                    }
                    TrayUiUpdate::SetUnavailableMenu(text) => {
                        let items = shared.menu_items.lock().unwrap().clone();
                        if let Some(m) = items {
                            match text {
                                Some(t) => {
                                    let _ = m.unavailable.set_text(t);
                                    if !unavailable_in_menu {
                                        let _ = m.menu.insert(&m.unavailable, 0);
                                        unavailable_in_menu = true;
                                    }
                                }
                                None => {
                                    if unavailable_in_menu {
                                        let _ = m.menu.remove(&m.unavailable);
                                        unavailable_in_menu = false;
                                    }
                                }
                            }
                        }
                    }
                    TrayUiUpdate::SetPauseText(label) => {
                        let item = shared.menu_items.lock().unwrap().as_ref().map(|m| m.pause.clone());
                        if let Some(it) = item {
                            let _ = it.set_text(label);
                        }
                    }
                    TrayUiUpdate::SetPetToggleText(label) => {
                        let item = shared.menu_items.lock().unwrap().as_ref().map(|m| m.pet_toggle.clone());
                        if let Some(it) = item {
                            let _ = it.set_text(label);
                        }
                    }
                    TrayUiUpdate::SetPetLockText(label) => {
                        let item = shared.menu_items.lock().unwrap().as_ref().map(|m| m.pet_lock.clone());
                        if let Some(it) = item {
                            let _ = it.set_text(label);
                        }
                    }
                    TrayUiUpdate::RefreshAllMenuTexts(labels) => {
                        let items = shared.menu_items.lock().unwrap().clone();
                        if let Some(m) = items {
                            let _ = m.settings.set_text(labels.settings);
                            let _ = m.pet_toggle.set_text(labels.pet_toggle);
                            let _ = m.pet_lock.set_text(labels.pet_lock);
                            let _ = m.pause.set_text(labels.pause);
                            let _ = m.quit.set_text(labels.quit);
                        }
                    }
                }
            }
        });
}
