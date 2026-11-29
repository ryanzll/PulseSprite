use crate::scene::{TintCurveMode, TintStopDef};
use pulsesprite_telemetry::{MetricReading, TelemetrySnapshot};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TrayMode {
    #[default]
    AutoParallel,
    AutoRotate,
    PriorityOnly,
    Pinned,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum PropDriver {
    #[default]
    None,
    Level,
    Rate,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "lowercase")]
pub enum MoodTintLevel {
    #[default]
    Normal,
    Warm,
    Hot,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "lowercase")]
pub enum FillStyle {
    None,
    #[default]
    Backdrop,
    Body,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BodyStageDef {
    pub min_value: f64,
    pub state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BodyAnimBinding {
    pub metric: String,
    #[serde(default)]
    pub fallback: Option<String>,
    #[serde(default = "default_rate_driver")]
    pub driver: PropDriver,
    #[serde(default = "default_body_levels")]
    pub levels: [f64; 2],
    #[serde(default = "default_fps_range")]
    pub fps_range: [f64; 2],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stages: Vec<BodyStageDef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linear_range: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linear_states: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MoodTintBinding {
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub metric: String,
    #[serde(default)]
    pub fallback: Option<String>,
    #[serde(default = "default_temp_levels")]
    pub levels: [f64; 2],
    #[serde(default)]
    pub stops: Vec<TintStopDef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<TintCurveMode>,
}

impl MoodTintBinding {
    pub fn effective_mode(&self) -> TintCurveMode {
        self.mode.unwrap_or_else(|| {
            if self.stops.len() > 2 {
                TintCurveMode::Step
            } else {
                TintCurveMode::Linear
            }
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FillGaugeBinding {
    #[serde(default)]
    pub style: FillStyle,
    #[serde(default = "default_fill_metric")]
    pub metric: String,
    #[serde(default)]
    pub fallback: Option<String>,
    #[serde(default = "default_fill_color")]
    pub color: String,
    #[serde(default = "default_fill_range")]
    pub range: [f64; 2],
    #[serde(default)]
    pub use_global_scale: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HeldPropBinding {
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub metric: String,
    #[serde(default)]
    pub fallback: Option<String>,
    pub prop: String,
    #[serde(default = "default_level_driver")]
    pub driver: PropDriver,
    #[serde(default = "default_prop_levels")]
    pub levels: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TraySlotBindings {
    pub body_anim: BodyAnimBinding,
    #[serde(default = "default_mood_tint")]
    pub mood_tint: MoodTintBinding,
    #[serde(default = "default_fill_gauge")]
    pub fill_gauge: FillGaugeBinding,
    #[serde(default = "default_disabled_held_prop")]
    pub held_prop: HeldPropBinding,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AlertRule {
    pub id: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub metric: String,
    #[serde(default)]
    pub fallback: Option<String>,
    pub gte: f64,
    #[serde(default = "default_enter")]
    pub enter: u32,
    #[serde(default = "default_exit")]
    pub exit: u32,
    pub anim: String,
    pub prop: String,
    #[serde(default = "default_priority")]
    pub priority: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RotationSlot {
    pub label: String,
    pub body_anim: BodyAnimBinding,
    pub held_prop: HeldPropBinding,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BindingProfile {
    #[serde(default = "default_profile_id")]
    pub id: String,
    #[serde(default = "default_profile_name")]
    pub name: String,
    #[serde(default)]
    pub tray_mode: TrayMode,
    #[serde(default = "default_rotation_interval")]
    pub rotation_interval_sec: f64,
    #[serde(default = "default_pinned_state")]
    pub pinned_state: String,
    #[serde(default = "default_pinned_fill_level")]
    pub pinned_fill_level: u8,
    #[serde(default = "default_pinned_prop")]
    pub pinned_prop: String,
    pub tray_bindings: TraySlotBindings,
    #[serde(default)]
    pub alerts: Vec<AlertRule>,
    #[serde(default)]
    pub tray_rotation_slots: Vec<RotationSlot>,
}

fn default_true() -> bool {
    true
}
fn default_rate_driver() -> PropDriver {
    PropDriver::Rate
}
fn default_level_driver() -> PropDriver {
    PropDriver::Level
}
fn default_body_levels() -> [f64; 2] {
    [30.0, 70.0]
}
fn default_fps_range() -> [f64; 2] {
    [0.5, 4.0]
}
fn default_temp_levels() -> [f64; 2] {
    [65.0, 80.0]
}
fn default_prop_levels() -> Vec<f64> {
    vec![50.0, 80.0, 92.0]
}
fn default_enter() -> u32 {
    2
}
fn default_exit() -> u32 {
    5
}
fn default_priority() -> u32 {
    10
}
fn default_profile_id() -> String {
    "custom".to_string()
}
fn default_profile_name() -> String {
    "自定义预设".to_string()
}
fn default_rotation_interval() -> f64 {
    5.0
}
fn default_pinned_state() -> String {
    "calm".to_string()
}
fn default_pinned_fill_level() -> u8 {
    4
}
fn default_pinned_prop() -> String {
    "builtin:none".to_string()
}
fn default_fill_metric() -> String {
    "mem.usage".to_string()
}
fn default_fill_color() -> String {
    "#7c8cf8".to_string()
}
fn default_fill_range() -> [f64; 2] {
    [0.0, 100.0]
}
pub fn default_fill_range_for_metric(metric: &str) -> [f64; 2] {
    if matches!(metric, "fan.cpu" | "fan.sys") {
        [800.0, 3500.0]
    } else if metric.starts_with("temp.") {
        [40.0, 90.0]
    } else {
        [0.0, 100.0]
    }
}
fn default_fill_gauge() -> FillGaugeBinding {
    FillGaugeBinding {
        style: FillStyle::Backdrop,
        metric: default_fill_metric(),
        fallback: None,
        color: default_fill_color(),
        range: default_fill_range(),
        use_global_scale: false,
    }
}
fn default_disabled_held_prop() -> HeldPropBinding {
    HeldPropBinding {
        enabled: false,
        metric: "mem.usage".to_string(),
        fallback: None,
        prop: "builtin:none".to_string(),
        driver: PropDriver::None,
        levels: vec![50.0, 80.0, 92.0],
    }
}
fn default_mood_tint() -> MoodTintBinding {
    MoodTintBinding {
        enabled: true,
        metric: "temp.cpu".to_string(),
        fallback: Some("cpu.usage".to_string()),
        levels: [65.0, 80.0],
        stops: Vec::new(),
        mode: None,
    }
}

impl Default for BindingProfile {
    fn default() -> Self {
        preset_daily_balanced()
    }
}

pub fn resolve_metric<'a>(
    snapshot: &'a TelemetrySnapshot,
    primary: &'a str,
    fallback: Option<&'a str>,
) -> Option<(&'a str, &'a MetricReading)> {
    if let Some(m) = snapshot.metrics.get(primary) {
        if m.available {
            return Some((primary, m));
        }
    }
    if let Some(fb) = fallback {
        if let Some(m) = snapshot.metrics.get(fb) {
            if m.available {
                return Some((fb, m));
            }
        }
    }
    None
}

pub fn preset_daily_balanced() -> BindingProfile {
    BindingProfile {
        id: "daily_balanced".to_string(),
        name: "日常综合".to_string(),
        tray_mode: TrayMode::AutoParallel,
        rotation_interval_sec: 5.0,
        pinned_state: "calm".to_string(),
        pinned_fill_level: 4,
        pinned_prop: "builtin:none".to_string(),
        tray_bindings: TraySlotBindings {
            body_anim: BodyAnimBinding {
                metric: "cpu.usage".to_string(),
                fallback: Some("mem.usage".to_string()),
                driver: PropDriver::Rate,
                levels: [30.0, 70.0],
                fps_range: [0.5, 4.0],
                stages: Vec::new(),
                linear_range: None,
                linear_states: None,
            },
            mood_tint: MoodTintBinding {
                enabled: true,
                metric: "temp.cpu".to_string(),
                fallback: Some("cpu.usage".to_string()),
                levels: [65.0, 80.0],
                stops: Vec::new(),
                mode: None,
            },
            fill_gauge: FillGaugeBinding {
                style: FillStyle::Backdrop,
                metric: "mem.usage".to_string(),
                fallback: None,
                color: "#7c8cf8".to_string(),
                range: [0.0, 100.0],
                use_global_scale: false,
            },
            held_prop: default_disabled_held_prop(),
        },
        alerts: Vec::new(),
        tray_rotation_slots: Vec::new(),
    }
}

pub fn preset_gaming_ai() -> BindingProfile {
    BindingProfile {
        id: "gaming_ai".to_string(),
        name: "游戏与 AI".to_string(),
        tray_mode: TrayMode::AutoParallel,
        rotation_interval_sec: 5.0,
        pinned_state: "active".to_string(),
        pinned_fill_level: 5,
        pinned_prop: "builtin:none".to_string(),
        tray_bindings: TraySlotBindings {
            body_anim: BodyAnimBinding {
                metric: "gpu.usage".to_string(),
                fallback: Some("cpu.usage".to_string()),
                driver: PropDriver::Rate,
                levels: [25.0, 70.0],
                fps_range: [0.8, 4.0],
                stages: Vec::new(),
                linear_range: None,
                linear_states: None,
            },
            mood_tint: MoodTintBinding {
                enabled: true,
                metric: "temp.gpu".to_string(),
                fallback: Some("temp.cpu".to_string()),
                levels: [65.0, 82.0],
                stops: Vec::new(),
                mode: None,
            },
            fill_gauge: FillGaugeBinding {
                style: FillStyle::Backdrop,
                metric: "fan.cpu".to_string(),
                fallback: Some("mem.usage".to_string()),
                color: "#a78bfa".to_string(),
                range: [800.0, 3500.0],
                use_global_scale: false,
            },
            held_prop: default_disabled_held_prop(),
        },
        alerts: Vec::new(),
        tray_rotation_slots: Vec::new(),
    }
}

pub fn preset_quiet_office() -> BindingProfile {
    BindingProfile {
        id: "quiet_office".to_string(),
        name: "静音办公".to_string(),
        tray_mode: TrayMode::AutoParallel,
        rotation_interval_sec: 5.0,
        pinned_state: "calm".to_string(),
        pinned_fill_level: 6,
        pinned_prop: "builtin:none".to_string(),
        tray_bindings: TraySlotBindings {
            body_anim: BodyAnimBinding {
                metric: "cpu.usage".to_string(),
                fallback: Some("mem.usage".to_string()),
                driver: PropDriver::Rate,
                levels: [40.0, 80.0],
                fps_range: [0.5, 2.0],
                stages: Vec::new(),
                linear_range: None,
                linear_states: None,
            },
            mood_tint: MoodTintBinding {
                enabled: true,
                metric: "temp.cpu".to_string(),
                fallback: Some("mem.usage".to_string()),
                levels: [75.0, 88.0],
                stops: Vec::new(),
                mode: None,
            },
            fill_gauge: FillGaugeBinding {
                style: FillStyle::Backdrop,
                metric: "battery.level".to_string(),
                fallback: Some("mem.usage".to_string()),
                color: "#34d399".to_string(),
                range: [0.0, 100.0],
                use_global_scale: false,
            },
            held_prop: default_disabled_held_prop(),
        },
        alerts: Vec::new(),
        tray_rotation_slots: Vec::new(),
    }
}

pub fn preset_profiles() -> Vec<BindingProfile> {
    vec![
        preset_daily_balanced(),
        preset_gaming_ai(),
        preset_quiet_office(),
    ]
}

pub fn preset_by_id(id: &str) -> Option<BindingProfile> {
    preset_profiles().into_iter().find(|p| p.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_profiles_include_all_three_channels_and_lookup_works() {
        let all = preset_profiles();
        assert_eq!(all.len(), 3);
        let daily = preset_by_id("daily_balanced").unwrap();
        assert_eq!(daily.tray_mode, TrayMode::AutoParallel);
        assert_eq!(daily.tray_bindings.fill_gauge.style, FillStyle::Backdrop);
        assert_eq!(daily.tray_bindings.fill_gauge.metric, "mem.usage");
        assert!(daily.alerts.is_empty());

        let gaming = preset_by_id("gaming_ai").unwrap();
        assert_eq!(gaming.tray_bindings.body_anim.metric, "gpu.usage");
        assert_eq!(gaming.tray_bindings.fill_gauge.metric, "fan.cpu");
        assert_eq!(gaming.tray_bindings.fill_gauge.range, [800.0, 3500.0]);

        let quiet = preset_by_id("quiet_office").unwrap();
        assert_eq!(quiet.tray_mode, TrayMode::AutoParallel);
        assert_eq!(quiet.tray_bindings.fill_gauge.style, FillStyle::Backdrop);
        assert_eq!(quiet.tray_bindings.fill_gauge.metric, "battery.level");
        assert!(preset_by_id("unknown").is_none());
    }
}
