use crate::i18n::AppLanguage;
use pulsesprite_core::{preset_daily_balanced, BindingProfile, ScenePackOverride, UnavailablePolicy};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

fn default_true() -> bool {
    true
}

fn default_pet_size() -> u32 {
    64
}

fn default_opacity() -> u8 {
    100
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FloatingPetConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_pet_size")]
    pub size_px: u32,
    #[serde(default = "default_true")]
    pub show_metrics: bool,
    #[serde(default)]
    pub click_through: bool,
    #[serde(default = "default_opacity")]
    pub opacity: u8,
    #[serde(default)]
    pub x: Option<i32>,
    #[serde(default)]
    pub y: Option<i32>,
}

impl Default for FloatingPetConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            size_px: 64,
            show_metrics: true,
            click_through: false,
            opacity: 100,
            x: None,
            y: None,
        }
    }
}

impl FloatingPetConfig {
    pub fn normalized(mut self) -> Self {
        self.size_px = match self.size_px {
            0..=55 => 48,
            56..=80 => 64,
            _ => 96,
        };
        self.opacity = self.opacity.clamp(35, 100);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MetricScalesConfig {
    #[serde(default = "default_temp_cpu_scale")]
    pub temp_cpu: [f64; 2],
    #[serde(default = "default_temp_gpu_scale")]
    pub temp_gpu: [f64; 2],
    #[serde(default = "default_fan_rpm_scale")]
    pub fan_rpm: [f64; 2],
    #[serde(default = "default_net_speed_scale")]
    pub net_speed: [f64; 2],
}

fn default_temp_cpu_scale() -> [f64; 2] {
    [35.0, 95.0]
}
fn default_temp_gpu_scale() -> [f64; 2] {
    [35.0, 90.0]
}
fn default_fan_rpm_scale() -> [f64; 2] {
    [800.0, 3500.0]
}
fn default_net_speed_scale() -> [f64; 2] {
    [0.0, 100.0]
}

impl Default for MetricScalesConfig {
    fn default() -> Self {
        Self {
            temp_cpu: default_temp_cpu_scale(),
            temp_gpu: default_temp_gpu_scale(),
            fan_rpm: default_fan_rpm_scale(),
            net_speed: default_net_speed_scale(),
        }
    }
}

fn normalize_pair(pair: [f64; 2], lo_bound: f64, hi_bound: f64, default_pair: [f64; 2]) -> [f64; 2] {
    let mut a = if pair[0].is_finite() {
        pair[0].clamp(lo_bound, hi_bound)
    } else {
        default_pair[0]
    };
    let mut b = if pair[1].is_finite() {
        pair[1].clamp(lo_bound, hi_bound)
    } else {
        default_pair[1]
    };
    if b <= a {
        a = default_pair[0];
        b = default_pair[1];
    }
    [a, b]
}

impl MetricScalesConfig {
    pub fn normalized(mut self) -> Self {
        self.temp_cpu = normalize_pair(self.temp_cpu, 0.0, 150.0, default_temp_cpu_scale());
        self.temp_gpu = normalize_pair(self.temp_gpu, 0.0, 150.0, default_temp_gpu_scale());
        self.fan_rpm = normalize_pair(self.fan_rpm, 0.0, 20000.0, default_fan_rpm_scale());
        self.net_speed = normalize_pair(self.net_speed, 0.0, 100000.0, default_net_speed_scale());
        self
    }

    pub fn apply_to_snapshot(&self, snap: &mut pulsesprite_telemetry::TelemetrySnapshot) {
        let recalc = |m: &mut pulsesprite_telemetry::MetricReading, range: [f64; 2]| {
            if m.available && range[1] > range[0] {
                m.ratio = ((m.value - range[0]) / (range[1] - range[0])).clamp(0.0, 1.0);
            }
        };
        if let Some(m) = snap.metrics.get_mut("temp.cpu") {
            recalc(m, self.temp_cpu);
        }
        if let Some(m) = snap.metrics.get_mut("temp.gpu") {
            recalc(m, self.temp_gpu);
        }
        if let Some(m) = snap.metrics.get_mut("fan.cpu") {
            recalc(m, self.fan_rpm);
        }
        if let Some(m) = snap.metrics.get_mut("fan.sys") {
            recalc(m, self.fan_rpm);
        }
        if let Some(m) = snap.metrics.get_mut("net.speed") {
            recalc(m, self.net_speed);
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SensorSourcePreference {
    #[default]
    Ask,
    ExternalServer,
    BuiltinPawnIo,
    Disabled,
}

fn default_external_http_port() -> u16 {
    8085
}

fn default_helper_http_port() -> u16 {
    28985
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SensorSourceConfig {
    #[serde(default)]
    pub preference: SensorSourcePreference,
    #[serde(default)]
    pub remembered: bool,
    #[serde(default)]
    pub external_app_path: Option<String>,
    #[serde(default)]
    pub auto_launch_external: bool,
    #[serde(default = "default_external_http_port")]
    pub external_http_port: u16,
    #[serde(default = "default_helper_http_port")]
    pub helper_http_port: u16,
}

impl Default for SensorSourceConfig {
    fn default() -> Self {
        Self {
            preference: SensorSourcePreference::Ask,
            remembered: false,
            external_app_path: None,
            auto_launch_external: false,
            external_http_port: default_external_http_port(),
            helper_http_port: default_helper_http_port(),
        }
    }
}

impl SensorSourceConfig {
    pub fn normalized(mut self) -> Self {
        if self.external_http_port < 1024 {
            self.external_http_port = default_external_http_port();
        }
        if self.helper_http_port < 1024 {
            self.helper_http_port = default_helper_http_port();
        }
        if self.helper_http_port == self.external_http_port {
            self.helper_http_port = default_helper_http_port();
        }
        self.external_app_path = self
            .external_app_path
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub active_pack_id: Option<String>,
    #[serde(default)]
    pub active_pack_path: Option<String>,
    #[serde(default = "preset_daily_balanced")]
    pub binding_profile: BindingProfile,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub simulation_enabled: bool,
    #[serde(default)]
    pub pet: FloatingPetConfig,
    #[serde(default)]
    pub scene_overrides: BTreeMap<String, ScenePackOverride>,
    #[serde(default)]
    pub language: AppLanguage,
    #[serde(default)]
    pub metric_scales: MetricScalesConfig,
    #[serde(default)]
    pub sensor_source: SensorSourceConfig,
    /// What to draw when a bound metric cannot be read (default: hide).
    #[serde(default)]
    pub unavailable_policy: UnavailablePolicy,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            active_pack_id: None,
            active_pack_path: None,
            binding_profile: preset_daily_balanced(),
            paused: false,
            simulation_enabled: false,
            pet: FloatingPetConfig::default(),
            scene_overrides: BTreeMap::new(),
            language: AppLanguage::ZhCn,
            metric_scales: MetricScalesConfig::default(),
            sensor_source: SensorSourceConfig::default(),
            unavailable_policy: UnavailablePolicy::default(),
        }
    }
}

impl AppConfig {
    /// Migrates legacy single `"fan.rpm"` metric keys in saved profiles and scene overrides
    /// to `"fan.cpu"`. Returns `true` if any field was updated.
    pub fn migrate_legacy_metrics(&mut self) -> bool {
        fn rewrite_str(s: &mut String) -> bool {
            if s == "fan.rpm" {
                *s = "fan.cpu".to_string();
                true
            } else {
                false
            }
        }
        fn rewrite_opt(opt: &mut Option<String>) -> bool {
            opt.as_mut().is_some_and(rewrite_str)
        }
        fn rewrite_nested_opt(opt: &mut Option<Option<String>>) -> bool {
            opt.as_mut().is_some_and(rewrite_opt)
        }

        let mut changed = false;
        let tb = &mut self.binding_profile.tray_bindings;
        changed |= rewrite_str(&mut tb.body_anim.metric);
        changed |= rewrite_str(&mut tb.mood_tint.metric);
        changed |= rewrite_str(&mut tb.fill_gauge.metric);

        for pack_ov in self.scene_overrides.values_mut() {
            for layer_ov in pack_ov.layer_overrides.values_mut() {
                changed |= rewrite_nested_opt(&mut layer_ov.metric);
                changed |= rewrite_nested_opt(&mut layer_ov.tint_metric);
                changed |= rewrite_opt(&mut layer_ov.opacity_metric);
            }
        }
        changed
    }
}

pub fn config_file_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("PulseSprite").join("config.json"))
}

pub fn load_app_config() -> AppConfig {
    let Some(path) = config_file_path() else {
        return AppConfig::default();
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return AppConfig::default();
    };
    let mut cfg: AppConfig = serde_json::from_str(&raw).unwrap_or_default();
    cfg.pet = cfg.pet.normalized();
    cfg.metric_scales = cfg.metric_scales.normalized();
    cfg.sensor_source = cfg.sensor_source.normalized();
    if cfg.migrate_legacy_metrics() {
        let _ = save_app_config(&cfg);
    }
    cfg
}

pub fn save_app_config(cfg: &AppConfig) -> Result<(), String> {
    let Some(path) = config_file_path() else {
        return Err("config directory unavailable".to_string());
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create config dir failed: {e}"))?;
    }
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("serialize config failed: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("write config failed: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_config_without_pet_defaults_cleanly() {
        let legacy = r#"{"paused":true,"simulation_enabled":false}"#;
        let parsed: AppConfig = serde_json::from_str(legacy).unwrap();
        assert!(parsed.paused);
        assert!(parsed.pet.enabled);
        assert_eq!(parsed.pet.size_px, 64);
        assert!(parsed.pet.show_metrics);
        assert!(!parsed.pet.click_through);
        assert!(parsed.scene_overrides.is_empty());
        assert_eq!(parsed.language, AppLanguage::ZhCn);
    }

    #[test]
    fn config_language_round_trips_cleanly() {
        let mut cfg = AppConfig::default();
        cfg.language = AppLanguage::EnUs;
        let json = serde_json::to_string(&cfg).unwrap();
        let parsed: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.language, AppLanguage::EnUs);
    }

    #[test]
    fn pet_config_normalizes_sizes_and_opacity() {
        let cfg = FloatingPetConfig {
            size_px: 50,
            opacity: 10,
            ..Default::default()
        }
        .normalized();
        assert_eq!(cfg.size_px, 48);
        assert_eq!(cfg.opacity, 35);
    }

    #[test]
    fn metric_scales_normalize_and_recompute_snapshot_ratios() {
        let scales = MetricScalesConfig {
            temp_cpu: [40.0, 80.0],
            fan_rpm: [5000.0, 100.0], // invalid reversed -> fallback to [800, 3500]
            ..Default::default()
        }
        .normalized();
        assert_eq!(scales.temp_cpu, [40.0, 80.0]);
        assert_eq!(scales.fan_rpm, [800.0, 3500.0]);

        let mut snap = pulsesprite_telemetry::TelemetrySnapshot::from_raw(
            pulsesprite_telemetry::RawTelemetrySample {
                temp_cpu_c: Some((60.0, "test".to_string())),
                fan_cpu_rpm: Some((2150, "test".to_string())),
                ..Default::default()
            },
        );
        scales.apply_to_snapshot(&mut snap);
        assert!((snap.metrics["temp.cpu"].ratio - 0.5).abs() < 1e-6);
        assert!((snap.metrics["fan.cpu"].ratio - 0.5).abs() < 1e-6);
    }

    #[test]
    fn migrates_legacy_fan_rpm_bindings_to_fan_cpu() {
        let mut cfg = AppConfig::default();
        cfg.binding_profile.tray_bindings.fill_gauge.metric = "fan.rpm".to_string();

        let mut layer_ov = pulsesprite_core::SceneLayerOverride::default();
        layer_ov.metric = Some(Some("fan.rpm".to_string()));
        layer_ov.tint_metric = Some(Some("fan.rpm".to_string()));
        layer_ov.opacity_metric = Some("fan.rpm".to_string());

        let mut pack_ov = ScenePackOverride::default();
        pack_ov.layer_overrides.insert("prop_pinwheel".to_string(), layer_ov);
        cfg.scene_overrides.insert("sprite_aqua_star".to_string(), pack_ov);

        assert!(cfg.migrate_legacy_metrics());
        assert_eq!(cfg.binding_profile.tray_bindings.fill_gauge.metric, "fan.cpu");
        let migrated_layer = &cfg.scene_overrides["sprite_aqua_star"].layer_overrides["prop_pinwheel"];
        assert_eq!(migrated_layer.metric, Some(Some("fan.cpu".to_string())));
        assert_eq!(migrated_layer.tint_metric, Some(Some("fan.cpu".to_string())));
        assert_eq!(migrated_layer.opacity_metric.as_deref(), Some("fan.cpu"));
        assert!(!cfg.migrate_legacy_metrics());
    }

    #[test]
    fn unavailable_policy_defaults_to_hide_and_legacy_fallback_config_loads() {
        let cfg: AppConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(cfg.unavailable_policy, UnavailablePolicy::Hide);
        let cfg: AppConfig = serde_json::from_str(
            r#"{"unavailable_policy":"static","binding_profile":{"tray_bindings":{
            "body_anim":{"metric":"cpu.usage","fallback":"mem.usage"}}}}"#,
        )
        .unwrap();
        assert_eq!(cfg.unavailable_policy, UnavailablePolicy::Static);
        assert_eq!(cfg.binding_profile.tray_bindings.body_anim.metric, "cpu.usage");
    }

    #[test]
    fn stale_tray_body_speed_config_fields_still_load() {
        // Configs written before the animation-driven tray carry the body-speed binding details,
        // prop bindings, alerts and rotation slots. They load, and the dead fields are dropped.
        let cfg: AppConfig = serde_json::from_str(
            r#"{"binding_profile":{"tray_mode":"PINNED","pinned_state":"hot","pinned_fill_level":2,
            "tray_bindings":{
              "body_anim":{"metric":"gpu.usage","driver":"rate","levels":[25,70],"fps_range":[1.6,5],
                "stages":[{"min_value":0,"state":"calm"}],"linear_range":[20,80]},
              "fill_gauge":{"metric":"mem.usage"},
              "held_prop":{"metric":"mem.usage","prop":"builtin:none"}},
            "alerts":[{"id":"a","metric":"cpu.usage","gte":90,"anim":"hot","prop":"x"}],
            "tray_rotation_slots":[]}}"#,
        )
        .expect("stale config loads");
        assert_eq!(cfg.binding_profile.tray_mode, pulsesprite_core::TrayMode::Pinned);
        assert_eq!(cfg.binding_profile.pinned_fill_level, 2);
        assert_eq!(cfg.binding_profile.tray_bindings.body_anim.metric, "gpu.usage");
        let out = serde_json::to_string(&cfg).unwrap();
        for stale in ["held_prop", "alerts", "fps_range", "linear_range", "pinned_state"] {
            assert!(!out.contains(stale), "{stale} should not be written back: {out}");
        }
    }

    #[test]
    fn sensor_source_config_normalizes_and_round_trips() {
        let cfg = SensorSourceConfig {
            preference: SensorSourcePreference::BuiltinPawnIo,
            remembered: true,
            external_app_path: Some("  C:\\Tools\\LibreHardwareMonitor.exe  ".to_string()),
            auto_launch_external: true,
            external_http_port: 80,
            helper_http_port: 8085,
        }
        .normalized();
        assert!(cfg.auto_launch_external);
        assert_eq!(cfg.external_http_port, 8085);
        assert_eq!(cfg.helper_http_port, 28985);
        assert_eq!(
            cfg.external_app_path.as_deref(),
            Some("C:\\Tools\\LibreHardwareMonitor.exe")
        );

        let mut app = AppConfig::default();
        app.sensor_source = cfg;
        let json = serde_json::to_string(&app).unwrap();
        let back: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.sensor_source, app.sensor_source);
    }
}
