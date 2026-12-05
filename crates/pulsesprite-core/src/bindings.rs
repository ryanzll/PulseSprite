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

/// The profile's primary metric. The tray body itself is driven by the pack's tray layers; this
/// metric only leads the ordering of the desktop sprite's metric chips and the tooltip summary.
/// Stored under the legacy `body_anim` key; other legacy fields of that object are ignored.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PrimaryMetricBinding {
    pub metric: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MoodTintBinding {
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub metric: String,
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
    #[serde(default = "default_fill_color")]
    pub color: String,
    #[serde(default = "default_fill_range")]
    pub range: [f64; 2],
    #[serde(default)]
    pub use_global_scale: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TraySlotBindings {
    pub body_anim: PrimaryMetricBinding,
    #[serde(default = "default_mood_tint")]
    pub mood_tint: MoodTintBinding,
    #[serde(default = "default_fill_gauge")]
    pub fill_gauge: FillGaugeBinding,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BindingProfile {
    #[serde(default = "default_profile_id")]
    pub id: String,
    #[serde(default = "default_profile_name")]
    pub name: String,
    #[serde(default)]
    pub tray_mode: TrayMode,
    #[serde(default = "default_pinned_fill_level")]
    pub pinned_fill_level: u8,
    pub tray_bindings: TraySlotBindings,
}

fn default_true() -> bool {
    true
}
fn default_temp_levels() -> [f64; 2] {
    [65.0, 80.0]
}
fn default_profile_id() -> String {
    "custom".to_string()
}
fn default_profile_name() -> String {
    "自定义预设".to_string()
}
fn default_pinned_fill_level() -> u8 {
    4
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
fn default_fill_gauge() -> FillGaugeBinding {
    FillGaugeBinding {
        style: FillStyle::Backdrop,
        metric: default_fill_metric(),
        color: default_fill_color(),
        range: default_fill_range(),
        use_global_scale: false,
    }
}
fn default_mood_tint() -> MoodTintBinding {
    MoodTintBinding {
        enabled: true,
        metric: "temp.cpu".to_string(),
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

/// Looks up an available reading for `metric`. There is intentionally no substitute
/// metric: if the requested one cannot be read the caller must treat it as unavailable.
pub fn resolve_metric<'a>(
    snapshot: &'a TelemetrySnapshot,
    metric: &'a str,
) -> Option<(&'a str, &'a MetricReading)> {
    snapshot
        .metrics
        .get(metric)
        .filter(|m| m.available)
        .map(|m| (metric, m))
}

pub fn preset_daily_balanced() -> BindingProfile {
    BindingProfile {
        id: "daily_balanced".to_string(),
        name: "日常综合".to_string(),
        tray_mode: TrayMode::AutoParallel,
        pinned_fill_level: 4,
        tray_bindings: TraySlotBindings {
            body_anim: PrimaryMetricBinding {
                metric: "cpu.usage".to_string(),
            },
            mood_tint: MoodTintBinding {
                enabled: true,
                metric: "temp.cpu".to_string(),
                levels: [65.0, 80.0],
                stops: Vec::new(),
                mode: None,
            },
            fill_gauge: FillGaugeBinding {
                style: FillStyle::Backdrop,
                metric: "mem.usage".to_string(),
                color: "#7c8cf8".to_string(),
                range: [0.0, 100.0],
                use_global_scale: false,
            },
        },
    }
}

pub fn preset_gaming_ai() -> BindingProfile {
    BindingProfile {
        id: "gaming_ai".to_string(),
        name: "游戏与 AI".to_string(),
        tray_mode: TrayMode::AutoParallel,
        pinned_fill_level: 5,
        tray_bindings: TraySlotBindings {
            body_anim: PrimaryMetricBinding {
                metric: "gpu.usage".to_string(),
            },
            mood_tint: MoodTintBinding {
                enabled: true,
                metric: "temp.gpu".to_string(),
                levels: [65.0, 82.0],
                stops: Vec::new(),
                mode: None,
            },
            fill_gauge: FillGaugeBinding {
                style: FillStyle::Backdrop,
                metric: "fan.cpu".to_string(),
                color: "#a78bfa".to_string(),
                range: [800.0, 3500.0],
                use_global_scale: false,
            },
        },
    }
}

pub fn preset_quiet_office() -> BindingProfile {
    BindingProfile {
        id: "quiet_office".to_string(),
        name: "静音办公".to_string(),
        tray_mode: TrayMode::AutoParallel,
        pinned_fill_level: 6,
        tray_bindings: TraySlotBindings {
            body_anim: PrimaryMetricBinding {
                metric: "cpu.usage".to_string(),
            },
            mood_tint: MoodTintBinding {
                enabled: true,
                metric: "temp.cpu".to_string(),
                levels: [75.0, 88.0],
                stops: Vec::new(),
                mode: None,
            },
            fill_gauge: FillGaugeBinding {
                style: FillStyle::Backdrop,
                metric: "battery.level".to_string(),
                color: "#34d399".to_string(),
                range: [0.0, 100.0],
                use_global_scale: false,
            },
        },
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
    #[test]
    fn stale_pre_animation_profile_fields_are_ignored() {
        // Profiles saved by older versions carry the removed body-speed binding details, prop
        // bindings, alerts and rotation slots; they must still load and are dropped on save.
        let json = r#"{"tray_mode":"AUTO_ROTATE","rotation_interval_sec":7,"pinned_state":"hot",
            "pinned_fill_level":3,"pinned_prop":"builtin:none",
            "tray_bindings":{
              "body_anim":{"metric":"gpu.usage","driver":"rate","levels":[25,70],"fps_range":[1.6,5],
                "stages":[{"min_value":0,"state":"calm"}],"linear_range":[20,80],"linear_states":["calm","active"]},
              "held_prop":{"metric":"mem.usage","prop":"builtin:none","driver":"level"}},
            "alerts":[{"id":"a","metric":"cpu.usage","gte":90,"anim":"hot","prop":"x"}],
            "tray_rotation_slots":[{"label":"x","body_anim":{"metric":"cpu.usage"},"held_prop":{"metric":"m","prop":"p"}}]}"#;
        let p: BindingProfile = serde_json::from_str(json).expect("stale profile parses");
        assert_eq!(p.tray_mode, TrayMode::AutoRotate);
        assert_eq!(p.pinned_fill_level, 3);
        assert_eq!(p.tray_bindings.body_anim.metric, "gpu.usage");
        let out = serde_json::to_string(&p).unwrap();
        for stale in ["held_prop", "alerts", "tray_rotation_slots", "fps_range", "linear_range", "pinned_state"] {
            assert!(!out.contains(stale), "{stale} should be dropped: {out}");
        }
    }

    #[test]
    fn legacy_profiles_with_fallback_fields_still_parse_and_defaults_have_none() {
        let json = r#"{"tray_bindings":{
            "body_anim":{"metric":"gpu.usage","fallback":"cpu.usage"},
            "mood_tint":{"metric":"temp.gpu","fallback":"temp.cpu"},
            "fill_gauge":{"metric":"fan.cpu","fallback":"mem.usage","range":[800,3500]}}}"#;
        let p: BindingProfile = serde_json::from_str(json).expect("legacy profile parses");
        assert_eq!(p.tray_bindings.fill_gauge.metric, "fan.cpu");
        let out = serde_json::to_string(&p).unwrap();
        assert!(!out.contains("fallback"));
        assert!(!serde_json::to_string(&preset_gaming_ai()).unwrap().contains("fallback"));
    }

}
