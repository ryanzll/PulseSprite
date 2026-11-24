use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// All 9 standardized v2 metric dictionary keys.
pub const STANDARD_METRIC_KEYS: [&str; 9] = [
    "cpu.usage",
    "gpu.usage",
    "mem.usage",
    "disk.usage",
    "net.speed",
    "temp.cpu",
    "temp.gpu",
    "fan.rpm",
    "battery.level",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TemperatureReading {
    pub label: String,
    pub value_c: f64,
    pub available: bool,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FanReading {
    pub label: String,
    pub rpm: u32,
    pub available: bool,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MetricReading {
    pub value: f64,
    pub ratio: f64,
    pub unit: String,
    pub available: bool,
    pub source: String,
}

impl MetricReading {
    pub fn available(value: f64, ratio: f64, unit: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            value,
            ratio: ratio.clamp(0.0, 1.0),
            unit: unit.into(),
            available: true,
            source: source.into(),
        }
    }

    pub fn unavailable(unit: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            value: 0.0,
            ratio: 0.0,
            unit: unit.into(),
            available: false,
            source: source.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct TelemetryCapabilities {
    pub cpu: bool,
    pub gpu: bool,
    pub memory: bool,
    pub disk: bool,
    pub network: bool,
    pub battery: bool,
    pub temp_cpu: bool,
    pub temp_gpu: bool,
    pub fan: bool,
    pub elevated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SensorDiagnostic {
    pub sensor: String,
    pub backend: String,
    pub available: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TelemetrySnapshot {
    pub schema_version: u32,
    pub timestamp: u64,
    pub platform: String,
    pub cpu_usage: f64,
    pub gpu_usage: Option<f64>,
    pub memory_used_mb: f64,
    pub memory_total_mb: f64,
    pub memory_percent: f64,
    pub disk_usage: Option<f64>,
    pub disk_read_mbps: Option<f64>,
    pub disk_write_mbps: Option<f64>,
    pub net_rx_kbps: Option<f64>,
    pub net_tx_kbps: Option<f64>,
    pub net_total_mbps: Option<f64>,
    pub battery_percent: Option<f64>,
    pub battery_charging: Option<bool>,
    pub temperatures: Vec<TemperatureReading>,
    pub fans: Vec<FanReading>,
    pub metrics: BTreeMap<String, MetricReading>,
    pub capabilities: TelemetryCapabilities,
    pub diagnostics: Vec<SensorDiagnostic>,
}

pub fn normalize_percent(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    (value / 100.0).clamp(0.0, 1.0)
}

pub fn normalize_net_mbps(mbps: f64) -> f64 {
    if !mbps.is_finite() {
        return 0.0;
    }
    (mbps / 100.0).clamp(0.0, 1.0)
}

pub fn normalize_temp_c(temp_c: f64) -> f64 {
    if !temp_c.is_finite() {
        return 0.0;
    }
    ((temp_c - 30.0) / 70.0).clamp(0.0, 1.0)
}

pub fn normalize_fan_rpm(rpm: f64) -> f64 {
    if !rpm.is_finite() {
        return 0.0;
    }
    (rpm / 5000.0).clamp(0.0, 1.0)
}

pub fn current_unix_timestamp() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Raw inputs collected from a platform backend before building a canonical `TelemetrySnapshot`.
#[derive(Debug, Clone, Default)]
pub struct RawTelemetrySample {
    pub timestamp: u64,
    pub platform: String,
    pub elevated: bool,
    pub cpu_usage: Option<(f64, String)>,
    pub gpu_usage: Option<(f64, String)>,
    pub memory: Option<(f64, f64, f64, String)>, // (used_mb, total_mb, percent, source)
    pub disk_usage: Option<(f64, String)>,
    pub disk_read_mbps: Option<f64>,
    pub disk_write_mbps: Option<f64>,
    pub net_rx_kbps: Option<f64>,
    pub net_tx_kbps: Option<f64>,
    pub net_total_mbps: Option<(f64, String)>,
    pub battery: Option<(f64, bool, String)>,
    pub temperatures: Vec<TemperatureReading>,
    pub temp_cpu_c: Option<(f64, String)>,
    pub temp_gpu_c: Option<(f64, String)>,
    pub fans: Vec<FanReading>,
    pub fan_rpm: Option<(u32, String)>,
    pub diagnostics: Vec<SensorDiagnostic>,
}

impl TelemetrySnapshot {
    pub fn from_raw(raw: RawTelemetrySample) -> Self {
        let mut metrics = BTreeMap::new();
        let mut capabilities = TelemetryCapabilities {
            elevated: raw.elevated,
            ..Default::default()
        };

        let cpu_usage = if let Some((v, src)) = raw.cpu_usage {
            let clamped = v.clamp(0.0, 100.0);
            capabilities.cpu = true;
            metrics.insert(
                "cpu.usage".to_string(),
                MetricReading::available(clamped, normalize_percent(clamped), "%", src),
            );
            clamped
        } else {
            metrics.insert(
                "cpu.usage".to_string(),
                MetricReading::unavailable("%", "unavailable"),
            );
            0.0
        };

        let gpu_usage = if let Some((v, src)) = raw.gpu_usage {
            let clamped = v.clamp(0.0, 100.0);
            capabilities.gpu = true;
            metrics.insert(
                "gpu.usage".to_string(),
                MetricReading::available(clamped, normalize_percent(clamped), "%", src),
            );
            Some(clamped)
        } else {
            metrics.insert(
                "gpu.usage".to_string(),
                MetricReading::unavailable("%", "unavailable"),
            );
            None
        };

        let (memory_used_mb, memory_total_mb, memory_percent) =
            if let Some((used_mb, total_mb, pct, src)) = raw.memory {
                let clamped_pct = pct.clamp(0.0, 100.0);
                capabilities.memory = true;
                metrics.insert(
                    "mem.usage".to_string(),
                    MetricReading::available(clamped_pct, normalize_percent(clamped_pct), "%", src),
                );
                (used_mb.max(0.0), total_mb.max(0.0), clamped_pct)
            } else {
                metrics.insert(
                    "mem.usage".to_string(),
                    MetricReading::unavailable("%", "unavailable"),
                );
                (0.0, 0.0, 0.0)
            };

        let disk_usage = if let Some((v, src)) = raw.disk_usage {
            let clamped = v.clamp(0.0, 100.0);
            capabilities.disk = true;
            metrics.insert(
                "disk.usage".to_string(),
                MetricReading::available(clamped, normalize_percent(clamped), "%", src),
            );
            Some(clamped)
        } else {
            metrics.insert(
                "disk.usage".to_string(),
                MetricReading::unavailable("%", "unavailable"),
            );
            None
        };

        let net_total_mbps = if let Some((mbps, src)) = raw.net_total_mbps {
            let clean = mbps.max(0.0);
            capabilities.network = true;
            metrics.insert(
                "net.speed".to_string(),
                MetricReading::available(clean, normalize_net_mbps(clean), "Mbps", src),
            );
            Some(clean)
        } else {
            metrics.insert(
                "net.speed".to_string(),
                MetricReading::unavailable("Mbps", "unavailable"),
            );
            None
        };

        if let Some((temp_c, src)) = raw.temp_cpu_c {
            capabilities.temp_cpu = true;
            metrics.insert(
                "temp.cpu".to_string(),
                MetricReading::available(temp_c, normalize_temp_c(temp_c), "°C", src),
            );
        } else {
            metrics.insert(
                "temp.cpu".to_string(),
                MetricReading::unavailable("°C", "unavailable"),
            );
        }

        if let Some((temp_c, src)) = raw.temp_gpu_c {
            capabilities.temp_gpu = true;
            metrics.insert(
                "temp.gpu".to_string(),
                MetricReading::available(temp_c, normalize_temp_c(temp_c), "°C", src),
            );
        } else {
            metrics.insert(
                "temp.gpu".to_string(),
                MetricReading::unavailable("°C", "unavailable"),
            );
        }

        if let Some((rpm, src)) = raw.fan_rpm {
            capabilities.fan = true;
            metrics.insert(
                "fan.rpm".to_string(),
                MetricReading::available(rpm as f64, normalize_fan_rpm(rpm as f64), "rpm", src),
            );
        } else {
            metrics.insert(
                "fan.rpm".to_string(),
                MetricReading::unavailable("rpm", "unavailable"),
            );
        }

        let (battery_percent, battery_charging) =
            if let Some((pct, charging, src)) = raw.battery {
                let clamped = pct.clamp(0.0, 100.0);
                capabilities.battery = true;
                metrics.insert(
                    "battery.level".to_string(),
                    MetricReading::available(clamped, normalize_percent(clamped), "%", src),
                );
                (Some(clamped), Some(charging))
            } else {
                metrics.insert(
                    "battery.level".to_string(),
                    MetricReading::unavailable("%", "unavailable"),
                );
                (None, None)
            };

        Self {
            schema_version: 2,
            timestamp: raw.timestamp,
            platform: raw.platform,
            cpu_usage,
            gpu_usage,
            memory_used_mb,
            memory_total_mb,
            memory_percent,
            disk_usage,
            disk_read_mbps: raw.disk_read_mbps,
            disk_write_mbps: raw.disk_write_mbps,
            net_rx_kbps: raw.net_rx_kbps,
            net_tx_kbps: raw.net_tx_kbps,
            net_total_mbps,
            battery_percent,
            battery_charging,
            temperatures: raw.temperatures,
            fans: raw.fans,
            metrics,
            capabilities,
            diagnostics: raw.diagnostics,
        }
    }

    pub fn format_metrics_summary(&self) -> String {
        let cpu_str = format!("{}%", self.cpu_usage.round() as i64);
        let mem_str = format!("{}%", self.memory_percent.round() as i64);
        let gpu_str = self
            .gpu_usage
            .map(|v| format!("{}%", v.round() as i64))
            .unwrap_or_else(|| "N/A".to_string());
        let temp_str = self
            .metrics
            .get("temp.cpu")
            .filter(|m| m.available)
            .or_else(|| self.metrics.get("temp.gpu").filter(|m| m.available))
            .map(|m| format!("{}°C", m.value.round() as i64))
            .unwrap_or_else(|| "N/A".to_string());
        let fan_str = self
            .metrics
            .get("fan.rpm")
            .filter(|m| m.available)
            .map(|m| format!("{}rpm", m.value.round() as i64))
            .unwrap_or_else(|| "N/A".to_string());

        format!(
            "CPU {} | MEM {} | GPU {} | TEMP {} | FAN {}",
            cpu_str, mem_str, gpu_str, temp_str, fan_str
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_all_nine_standard_metric_keys() {
        let snap = TelemetrySnapshot::from_raw(RawTelemetrySample {
            timestamp: 1_700_000_000,
            platform: "windows".to_string(),
            ..Default::default()
        });

        assert_eq!(snap.schema_version, 2);
        assert_eq!(snap.metrics.len(), STANDARD_METRIC_KEYS.len());
        for key in STANDARD_METRIC_KEYS {
            let m = snap
                .metrics
                .get(key)
                .unwrap_or_else(|| panic!("missing metric key {key}"));
            assert!(!m.available, "unavailable sample must report available=false");
            assert_eq!(m.ratio, 0.0, "unavailable metric must have ratio=0.0");
        }
    }

    #[test]
    fn normalizes_and_clamps_ratios() {
        assert_eq!(normalize_percent(-10.0), 0.0);
        assert_eq!(normalize_percent(42.5), 0.425);
        assert_eq!(normalize_percent(150.0), 1.0);
        assert_eq!(normalize_percent(f64::NAN), 0.0);

        assert_eq!(normalize_net_mbps(-5.0), 0.0);
        assert_eq!(normalize_net_mbps(50.0), 0.5);
        assert_eq!(normalize_net_mbps(250.0), 1.0);

        assert_eq!(normalize_temp_c(20.0), 0.0);
        assert!((normalize_temp_c(65.0) - 0.5).abs() < 1e-9);
        assert_eq!(normalize_temp_c(120.0), 1.0);

        assert_eq!(normalize_fan_rpm(0.0), 0.0);
        assert_eq!(normalize_fan_rpm(2500.0), 0.5);
        assert_eq!(normalize_fan_rpm(7000.0), 1.0);
    }

    #[test]
    fn json_round_trip_and_summary_formatting() {
        let raw = RawTelemetrySample {
            timestamp: 1_700_000_123,
            platform: "windows".to_string(),
            elevated: false,
            cpu_usage: Some((14.4, "GetSystemTimes".to_string())),
            gpu_usage: Some((8.2, "PDH GPU Engine".to_string())),
            memory: Some((8192.0, 16384.0, 50.0, "GlobalMemoryStatusEx".to_string())),
            disk_usage: Some((12.0, "PDH PhysicalDisk".to_string())),
            disk_read_mbps: Some(1.5),
            disk_write_mbps: Some(0.5),
            net_rx_kbps: Some(120.0),
            net_tx_kbps: Some(30.0),
            net_total_mbps: Some((0.15, "GetIfTable2".to_string())),
            battery: Some((88.0, true, "GetSystemPowerStatus".to_string())),
            temperatures: vec![],
            temp_cpu_c: None,
            temp_gpu_c: None,
            fans: vec![],
            fan_rpm: None,
            diagnostics: vec![SensorDiagnostic {
                sensor: "temp.cpu".to_string(),
                backend: "WMI MSAcpi_ThermalZoneTemperature".to_string(),
                available: false,
                detail: "0x80041003 Access denied".to_string(),
            }],
        };

        let snap = TelemetrySnapshot::from_raw(raw);
        let json = serde_json::to_string(&snap).expect("serialize");
        let back: TelemetrySnapshot = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(snap, back);
        assert_eq!(
            snap.format_metrics_summary(),
            "CPU 14% | MEM 50% | GPU 8% | TEMP N/A | FAN N/A"
        );
        assert!(!snap.metrics["temp.cpu"].available);
        assert_eq!(snap.metrics["temp.cpu"].ratio, 0.0);
        assert!(snap.capabilities.cpu);
        assert!(!snap.capabilities.temp_cpu);
        assert!(!snap.capabilities.elevated);
    }
}
