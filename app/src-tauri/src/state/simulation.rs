use pulsesprite_telemetry::{
    RawTelemetrySample, TelemetrySnapshot,
    STANDARD_METRIC_KEYS,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tauri::AppHandle;
use crate::state::AppSharedState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimMetricInput {
    pub value: f64,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulationState {
    pub enabled: bool,
    pub metrics: BTreeMap<String, SimMetricInput>,
}

impl Default for SimulationState {
    fn default() -> Self {
        let mut metrics = BTreeMap::new();
        let defaults = [
            ("cpu.usage", 22.0, true),
            ("gpu.usage", 18.0, true),
            ("mem.usage", 56.0, true),
            ("disk.usage", 8.0, true),
            ("net.speed", 4.5, true),
            ("temp.cpu", 54.0, true),
            ("temp.gpu", 48.0, false),
            ("fan.cpu", 1600.0, false),
            ("fan.sys", 1200.0, false),
            ("battery.level", 85.0, false),
        ];
        for (k, v, avail) in defaults {
            metrics.insert(
                k.to_string(),
                SimMetricInput {
                    value: v,
                    available: avail,
                },
            );
        }
        Self {
            enabled: false,
            metrics,
        }
    }
}

impl SimulationState {
    pub fn build_snapshot(&self) -> TelemetrySnapshot {
        let val = |key: &str| -> Option<(f64, String)> {
            self.metrics
                .get(key)
                .filter(|m| m.available)
                .map(|m| (m.value, "Simulation".to_string()))
        };
        let mem = val("mem.usage").map(|(pct, src)| {
            let clamped = pct.clamp(0.0, 100.0);
            let total_mb = 16384.0;
            (total_mb * (clamped / 100.0), total_mb, clamped, src)
        });
        let bat = val("battery.level").map(|(pct, src)| (pct, true, src));
        let fan_cpu = val("fan.cpu").map(|(rpm, src)| (rpm.max(0.0).round() as u32, src));
        let fan_sys = val("fan.sys").map(|(rpm, src)| (rpm.max(0.0).round() as u32, src));
        let net = val("net.speed");

        let mut raw = RawTelemetrySample {
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            platform: "windows (sim)".to_string(),
            elevated: false,
            cpu_usage: val("cpu.usage"),
            gpu_usage: val("gpu.usage"),
            memory: mem,
            disk_usage: val("disk.usage"),
            disk_read_mbps: Some(1.2),
            disk_write_mbps: Some(0.4),
            net_rx_kbps: net.as_ref().map(|(mbps, _)| mbps * 800.0),
            net_tx_kbps: net.as_ref().map(|(mbps, _)| mbps * 200.0),
            net_total_mbps: net,
            battery: bat,
            temperatures: vec![],
            temp_cpu_c: val("temp.cpu"),
            temp_gpu_c: val("temp.gpu"),
            fans: vec![],
            fan_cpu_rpm: fan_cpu,
            fan_sys_rpm: fan_sys,
            diagnostics: vec![],
        };
        for key in STANDARD_METRIC_KEYS {
            if !self.metrics.contains_key(key) {
                raw.diagnostics.clear();
            }
        }
        TelemetrySnapshot::from_raw(raw)
    }
}

impl AppSharedState {
    pub fn disable_simulation(&self, app: &AppHandle) {
        let was_enabled = {
            let mut sim = self.simulation.lock().unwrap();
            let prev = sim.enabled;
            sim.enabled = false;
            prev
        };
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.simulation_enabled = false;
        }
        if was_enabled {
            if let Some(real_snap) = self.last_real_snapshot.lock().unwrap().clone() {
                self.apply_telemetry_snapshot(app, real_snap);
            }
        }
    }
}
