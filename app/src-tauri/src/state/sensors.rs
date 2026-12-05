use crate::config::SensorSourcePreference;
use crate::sensor_helper::{
    is_external_snapshot_active, stop_sensor_helper, SensorPromptKind, SensorRuntimeStatus,
};
use pulsesprite_telemetry::{
    probe_external_sensor_server, SensorBridgeConfig, TelemetrySnapshot,
};
use std::sync::Arc;
use tauri::AppHandle;
use crate::state::AppSharedState;
use crate::tray::open_settings_window;

impl AppSharedState {
    pub fn current_bridge_config(&self) -> SensorBridgeConfig {
        let cfg = self.config.lock().unwrap().sensor_source.clone();
        self.sensor_tracker.lock().unwrap().build_bridge_config(&cfg)
    }

    pub fn current_sensor_status(&self) -> SensorRuntimeStatus {
        let cfg = self.config.lock().unwrap().sensor_source.clone();
        self.sensor_tracker.lock().unwrap().to_status(&cfg)
    }

    pub fn reprobe_sensor_sources(&self) -> SensorRuntimeStatus {
        let ext_port = self.config.lock().unwrap().sensor_source.external_http_port;
        let ext_name = probe_external_sensor_server(ext_port);
        {
            let mut t = self.sensor_tracker.lock().unwrap();
            t.last_external_online = ext_name.is_some();
            t.last_external_name = ext_name.clone();
            if ext_name.is_some() {
                t.session_had_external = true;
                t.external_miss_streak = 0;
                t.disconnected_dismissed_this_session = false;
                if matches!(
                    t.pending_prompt,
                    Some(SensorPromptKind::StartupNoServer | SensorPromptKind::ExternalDisconnected)
                ) {
                    t.pending_prompt = None;
                }
            }
        }
        self.current_sensor_status()
    }

    pub fn handle_real_telemetry_tick(
        &self,
        app: &AppHandle,
        shared_arc: &Arc<AppSharedState>,
        snap: &TelemetrySnapshot,
    ) {
        let (check_disconnect, ext_port) = {
            let cfg = self.config.lock().unwrap().sensor_source.clone();
            let mut t = self.sensor_tracker.lock().unwrap();
            t.update_from_snapshot(snap);
            let mut should_check = false;
            if !is_external_snapshot_active(snap)
                && t.session_had_external
                && !t.helper_enabled_this_session
                && !t.disconnected_dismissed_this_session
                && cfg.preference != SensorSourcePreference::Disabled
                && cfg.preference != SensorSourcePreference::BuiltinPawnIo
            {
                t.external_miss_streak = t.external_miss_streak.saturating_add(1);
                if t.external_miss_streak >= 15 && t.pending_prompt.is_none() {
                    should_check = true;
                }
            }
            (should_check, cfg.external_http_port)
        };

        if check_disconnect {
            if let Some(ext_name) = probe_external_sensor_server(ext_port) {
                let mut t = self.sensor_tracker.lock().unwrap();
                t.last_external_online = true;
                t.last_external_name = Some(ext_name);
                t.external_miss_streak = 0;
            } else {
                {
                    let mut t = self.sensor_tracker.lock().unwrap();
                    t.last_external_online = false;
                    t.last_external_name = None;
                    t.pending_prompt = Some(SensorPromptKind::ExternalDisconnected);
                }
                let app_h = app.clone();
                let sh = Arc::clone(shared_arc);
                let _ = app.run_on_main_thread(move || {
                    open_settings_window(&app_h, &sh);
                });
            }
        }
    }

    pub fn shutdown_sensor_helper_if_any(&self) {
        let port = self.config.lock().unwrap().sensor_source.helper_http_port;
        let should_stop = {
            let mut t = self.sensor_tracker.lock().unwrap();
            let was = t.helper_enabled_this_session;
            t.helper_enabled_this_session = false;
            t.allow_both_this_session = false;
            was
        };
        if should_stop || crate::sensor_helper::is_helper_healthy(port) {
            stop_sensor_helper(port);
        }
    }
}
