use crate::config::MetricScalesConfig;
use crate::i18n::{self};
use pulsesprite_core::{
    collect_bound_metrics, unavailable_bound_metrics, UnavailablePolicy,
};
use pulsesprite_telemetry::TelemetrySnapshot;
use std::collections::BTreeSet;
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;
use crate::state::AppSharedState;
use crate::tray::TrayUiUpdate;

impl AppSharedState {
    pub fn record_real_snapshot(&self, snap: TelemetrySnapshot) {
        *self.last_real_snapshot.lock().unwrap() = Some(snap);
    }

    pub fn apply_telemetry_snapshot(
        &self,
        app: &AppHandle,
        mut snap: TelemetrySnapshot,
    ) {
        {
            let scales = self.config.lock().unwrap().metric_scales.clone();
            scales.apply_to_snapshot(&mut snap);
        }

        if !self.bench.fixed_visual {
            let resolved = self.resolver.lock().unwrap().process_telemetry(&snap);
            let switched = resolved.visual_switched;
            *self.active_visual.lock().unwrap() = resolved;
            if switched {
                let icon = self.current_tray_icon();
                self.dispatch_tray_icon(icon);
            }
        }

        if !self.bench.fixed_visual {
            self.refresh_availability(app, &snap);
        }

        let lang = self.current_language();
        let vis = self.active_visual.lock().unwrap().clone();
        let full_tip = self.format_tooltip(lang, Some(&snap), &vis);
        *self.snapshot.lock().unwrap() = Some(snap);

        let changed = {
            let mut prev = self.last_tooltip.lock().unwrap();
            if *prev != full_tip {
                *prev = full_tip.clone();
                true
            } else {
                false
            }
        };
        if changed {
            self.dispatch_tray_tooltip(full_tip);
        }
        self.render_and_dispatch_pet_frame();
    }

    /// Recomputes which bound metrics are unreadable, updating badge / menu / notification
    /// only when the set changes.
    fn refresh_availability(&self, app: &AppHandle, snap: &TelemetrySnapshot) {
        let profile = self.resolver.lock().unwrap().profile().clone();
        let pet_enabled = self.config.lock().unwrap().pet.enabled;
        let overrides = {
            let pack_id = self.pack.lock().unwrap().manifest.id.clone();
            self.config.lock().unwrap().scene_overrides.get(&pack_id).cloned()
        };
        let bound = {
            let pack = self.pack.lock().unwrap();
            let tray_metrics: Vec<String> = pack
                .tray
                .as_ref()
                .map(|t| {
                    t.layers
                        .iter()
                        .filter_map(|l| {
                            let ov = overrides.as_ref().and_then(|o| o.layer_overrides.get(&l.id));
                            if !ov.and_then(|o| o.enabled).unwrap_or(l.enabled) {
                                return None;
                            }
                            ov.and_then(|o| o.metric.clone())
                                .unwrap_or_else(|| l.metric.clone())
                        })
                        .collect()
                })
                .unwrap_or_default();
            let scene = if pet_enabled {
                pack.scene.as_ref().map(|s| (&s.def, overrides.as_ref()))
            } else {
                None
            };
            collect_bound_metrics(&profile, scene, &tray_metrics)
        };
        let next = unavailable_bound_metrics(Some(snap), &bound);

        let changed = {
            let mut cur = self.unavailable.lock().unwrap();
            if *cur != next {
                *cur = next.clone();
                true
            } else {
                false
            }
        };
        if !changed {
            return;
        }

        let lang = self.current_language();
        let total: usize = next.iter().map(|u| u.effects).sum();
        let menu_text = if next.is_empty() {
            None
        } else {
            Some(i18n::menu_unavailable_text(lang, next.len()))
        };
        self.send_ui_update(TrayUiUpdate::SetUnavailableMenu(menu_text));
        // Redraw the tray icon so the badge appears / disappears immediately.
        let icon = self.current_tray_icon();
        self.dispatch_tray_icon(icon);

        let keys: BTreeSet<String> = next.iter().map(|u| u.metric.clone()).collect();
        let fresh: Vec<String> = {
            let mut notified = self.notified_unavailable.lock().unwrap();
            if keys.is_empty() {
                notified.clear();
                Vec::new()
            } else {
                let fresh: Vec<String> =
                    keys.iter().filter(|k| !notified.contains(*k)).cloned().collect();
                notified.extend(keys.iter().cloned());
                notified.retain(|k| keys.contains(k));
                fresh
            }
        };
        if !fresh.is_empty() && !self.is_bench_mode() {
            let all: Vec<String> = keys.into_iter().collect();
            let body = i18n::notify_body(lang, &all, total);
            let title = i18n::strings(lang).notify_title;
            if let Err(err) = app.notification().builder().title(title).body(body).show() {
                eprintln!("[PulseSprite] Notification failed: {err}");
            }
        }
    }

    pub fn set_unavailable_policy(&self, app: &AppHandle, policy: UnavailablePolicy) {
        self.config.lock().unwrap().unavailable_policy = policy;
        self.scene_runtime.lock().unwrap().set_policy(policy);
        self.save_config_if_normal();
        let snap_opt = self.snapshot.lock().unwrap().clone();
        if let Some(snap) = snap_opt {
            self.apply_telemetry_snapshot(app, snap);
        } else {
            self.render_and_dispatch_pet_frame();
        }
    }

    pub fn update_metric_scales(
        &self,
        app: &AppHandle,
        scales: MetricScalesConfig,
    ) -> MetricScalesConfig {
        let normalized = scales.normalized();
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.metric_scales = normalized.clone();
        }
        self.save_config_if_normal();

        let sim_snap = {
            let sim = self.simulation.lock().unwrap();
            if sim.enabled {
                Some(sim.build_snapshot())
            } else {
                None
            }
        };
        let active_snap = sim_snap.or_else(|| self.last_real_snapshot.lock().unwrap().clone());
        if let Some(snap) = active_snap {
            self.apply_telemetry_snapshot(app, snap);
        }
        normalized
    }
}
