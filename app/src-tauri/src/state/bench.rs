use serde::Serialize;
use std::fs;
use tauri::{AppHandle, Manager};
use crate::state::AppSharedState;
use crate::tray::SETTINGS_WINDOW_LABEL;

#[derive(Debug, Clone, Serialize)]
pub struct BenchInfoPayload {
    pub pack_id: String,
    pub pack_name: String,
    pub pack_path: String,
    pub is_fallback: bool,
    pub has_scene: bool,
    pub fps: f64,
    pub paused: bool,
    pub prop: String,
    pub tray_px: u32,
    pub loaded_raw_frames: usize,
    pub window_open: bool,
    pub telemetry_summary: String,
    pub unavailable_bound: Vec<String>,
}

impl AppSharedState {
    pub fn write_bench_info(&self, app: &AppHandle, window_open_override: Option<bool>) {
        let Some(path) = &self.bench.info_out else {
            return;
        };
        let (pack_id, pack_name, pack_path, is_fallback, has_scene, loaded_raw_frames) = {
            let pack = self.pack.lock().unwrap();
            (
                pack.manifest.id.clone(),
                pack.manifest.name.clone(),
                pack.pack_path.to_string_lossy().to_string(),
                pack.is_fallback,
                pack.scene.is_some(),
                pack.loaded_raw_frames,
            )
        };
        let prop = {
            let vis = self.active_visual.lock().unwrap();
            format!("{:?}@{}/8", vis.fill_style, vis.fill_level)
        };
        let paused = *self.paused.lock().unwrap();
        let telemetry_summary = self
            .snapshot
            .lock()
            .unwrap()
            .as_ref()
            .map(|s| s.format_metrics_summary())
            .unwrap_or_else(|| "initializing".to_string());
        let window_open = window_open_override
            .unwrap_or_else(|| app.get_webview_window(SETTINGS_WINDOW_LABEL).is_some());

        let payload = BenchInfoPayload {
            pack_id,
            pack_name,
            pack_path,
            is_fallback,
            has_scene,
            fps: self.bench.fps,
            paused,
            prop,
            tray_px: self.tray_px,
            loaded_raw_frames,
            window_open,
            telemetry_summary,
            unavailable_bound: self
                .unavailable
                .lock()
                .unwrap()
                .iter()
                .map(|u| format!("{} ({} effects) {}", u.metric, u.effects, u.reason))
                .collect(),
        };

        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        if let Ok(json) = serde_json::to_string_pretty(&payload) {
            let _ = fs::write(path, json);
        }
    }
}
