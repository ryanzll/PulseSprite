use pacespirit_telemetry::{MetricReading, TelemetrySnapshot};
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
    #[serde(default = "default_pinned_prop")]
    pub pinned_prop: String,
    pub tray_bindings: TraySlotBindings,
    #[serde(default)]
    pub alerts: Vec<AlertRule>,
    #[serde(default = "default_rotation_slots")]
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
fn default_pinned_prop() -> String {
    "builtin:none".to_string()
}
fn default_mood_tint() -> MoodTintBinding {
    MoodTintBinding {
        enabled: true,
        metric: "temp.cpu".to_string(),
        fallback: Some("cpu.usage".to_string()),
        levels: [65.0, 80.0],
    }
}

fn default_rotation_slots() -> Vec<RotationSlot> {
    vec![
        RotationSlot {
            label: "CPU + 内存".to_string(),
            body_anim: BodyAnimBinding {
                metric: "cpu.usage".to_string(),
                fallback: None,
                driver: PropDriver::Rate,
                levels: [30.0, 70.0],
                fps_range: [0.5, 4.0],
            },
            held_prop: HeldPropBinding {
                enabled: true,
                metric: "mem.usage".to_string(),
                fallback: None,
                prop: "builtin:mem_bar".to_string(),
                driver: PropDriver::Level,
                levels: vec![50.0, 80.0, 92.0],
            },
        },
        RotationSlot {
            label: "GPU + 温度".to_string(),
            body_anim: BodyAnimBinding {
                metric: "gpu.usage".to_string(),
                fallback: Some("cpu.usage".to_string()),
                driver: PropDriver::Rate,
                levels: [30.0, 75.0],
                fps_range: [0.5, 4.0],
            },
            held_prop: HeldPropBinding {
                enabled: true,
                metric: "temp.cpu".to_string(),
                fallback: Some("disk.usage".to_string()),
                prop: "builtin:thermometer".to_string(),
                driver: PropDriver::Level,
                levels: vec![55.0, 70.0, 80.0],
            },
        },
        RotationSlot {
            label: "磁盘 + 网络".to_string(),
            body_anim: BodyAnimBinding {
                metric: "disk.usage".to_string(),
                fallback: Some("cpu.usage".to_string()),
                driver: PropDriver::Rate,
                levels: [25.0, 70.0],
                fps_range: [0.5, 4.0],
            },
            held_prop: HeldPropBinding {
                enabled: true,
                metric: "net.speed".to_string(),
                fallback: Some("mem.usage".to_string()),
                prop: "builtin:bolt".to_string(),
                driver: PropDriver::Rate,
                levels: vec![5.0, 30.0, 80.0],
            },
        },
    ]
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
        pinned_prop: "builtin:mem_bar".to_string(),
        tray_bindings: TraySlotBindings {
            body_anim: BodyAnimBinding {
                metric: "cpu.usage".to_string(),
                fallback: Some("mem.usage".to_string()),
                driver: PropDriver::Rate,
                levels: [30.0, 70.0],
                fps_range: [0.5, 4.0],
            },
            mood_tint: MoodTintBinding {
                enabled: true,
                metric: "temp.cpu".to_string(),
                fallback: Some("cpu.usage".to_string()),
                levels: [65.0, 80.0],
            },
            held_prop: HeldPropBinding {
                enabled: true,
                metric: "mem.usage".to_string(),
                fallback: None,
                prop: "builtin:mem_bar".to_string(),
                driver: PropDriver::Level,
                levels: vec![50.0, 80.0, 92.0],
            },
        },
        alerts: vec![
            AlertRule {
                id: "hot_alert".to_string(),
                enabled: true,
                metric: "temp.cpu".to_string(),
                fallback: None,
                gte: 80.0,
                enter: 2,
                exit: 5,
                anim: "hot".to_string(),
                prop: "builtin:thermometer".to_string(),
                priority: 1,
            },
            AlertRule {
                id: "fan_alert".to_string(),
                enabled: true,
                metric: "fan.rpm".to_string(),
                fallback: None,
                gte: 3000.0,
                enter: 2,
                exit: 5,
                anim: "fan".to_string(),
                prop: "builtin:windmill".to_string(),
                priority: 2,
            },
            AlertRule {
                id: "cpu_alert".to_string(),
                enabled: true,
                metric: "cpu.usage".to_string(),
                fallback: None,
                gte: 85.0,
                enter: 2,
                exit: 5,
                anim: "intense".to_string(),
                prop: "builtin:bolt".to_string(),
                priority: 3,
            },
            AlertRule {
                id: "mem_alert".to_string(),
                enabled: true,
                metric: "mem.usage".to_string(),
                fallback: None,
                gte: 92.0,
                enter: 2,
                exit: 5,
                anim: "intense".to_string(),
                prop: "builtin:mem_bar".to_string(),
                priority: 4,
            },
        ],
        tray_rotation_slots: default_rotation_slots(),
    }
}

pub fn preset_gaming_ai() -> BindingProfile {
    BindingProfile {
        id: "gaming_ai".to_string(),
        name: "游戏与 AI".to_string(),
        tray_mode: TrayMode::AutoParallel,
        rotation_interval_sec: 5.0,
        pinned_state: "active".to_string(),
        pinned_prop: "builtin:windmill".to_string(),
        tray_bindings: TraySlotBindings {
            body_anim: BodyAnimBinding {
                metric: "gpu.usage".to_string(),
                fallback: Some("cpu.usage".to_string()),
                driver: PropDriver::Rate,
                levels: [25.0, 70.0],
                fps_range: [0.8, 4.0],
            },
            mood_tint: MoodTintBinding {
                enabled: true,
                metric: "temp.gpu".to_string(),
                fallback: Some("temp.cpu".to_string()),
                levels: [65.0, 82.0],
            },
            held_prop: HeldPropBinding {
                enabled: true,
                metric: "mem.usage".to_string(),
                fallback: Some("disk.usage".to_string()),
                prop: "builtin:mem_bar".to_string(),
                driver: PropDriver::Level,
                levels: vec![55.0, 80.0, 92.0],
            },
        },
        alerts: vec![
            AlertRule {
                id: "gpu_hot_alert".to_string(),
                enabled: true,
                metric: "temp.gpu".to_string(),
                fallback: Some("temp.cpu".to_string()),
                gte: 82.0,
                enter: 2,
                exit: 5,
                anim: "hot".to_string(),
                prop: "builtin:thermometer".to_string(),
                priority: 1,
            },
            AlertRule {
                id: "gpu_full_alert".to_string(),
                enabled: true,
                metric: "gpu.usage".to_string(),
                fallback: None,
                gte: 90.0,
                enter: 2,
                exit: 5,
                anim: "intense".to_string(),
                prop: "builtin:bolt".to_string(),
                priority: 2,
            },
            AlertRule {
                id: "cpu_alert".to_string(),
                enabled: true,
                metric: "cpu.usage".to_string(),
                fallback: None,
                gte: 88.0,
                enter: 2,
                exit: 5,
                anim: "intense".to_string(),
                prop: "builtin:windmill".to_string(),
                priority: 3,
            },
        ],
        tray_rotation_slots: default_rotation_slots(),
    }
}

pub fn preset_quiet_office() -> BindingProfile {
    BindingProfile {
        id: "quiet_office".to_string(),
        name: "静音办公".to_string(),
        tray_mode: TrayMode::AutoRotate,
        rotation_interval_sec: 5.0,
        pinned_state: "calm".to_string(),
        pinned_prop: "builtin:battery".to_string(),
        tray_bindings: TraySlotBindings {
            body_anim: BodyAnimBinding {
                metric: "cpu.usage".to_string(),
                fallback: Some("mem.usage".to_string()),
                driver: PropDriver::Rate,
                levels: [40.0, 80.0],
                fps_range: [0.5, 2.0],
            },
            mood_tint: MoodTintBinding {
                enabled: true,
                metric: "temp.cpu".to_string(),
                fallback: Some("mem.usage".to_string()),
                levels: [75.0, 88.0],
            },
            held_prop: HeldPropBinding {
                enabled: true,
                metric: "battery.level".to_string(),
                fallback: Some("mem.usage".to_string()),
                prop: "builtin:battery".to_string(),
                driver: PropDriver::Level,
                levels: vec![30.0, 60.0, 85.0],
            },
        },
        alerts: vec![
            AlertRule {
                id: "hot_alert".to_string(),
                enabled: true,
                metric: "temp.cpu".to_string(),
                fallback: None,
                gte: 85.0,
                enter: 2,
                exit: 5,
                anim: "hot".to_string(),
                prop: "builtin:thermometer".to_string(),
                priority: 1,
            },
            AlertRule {
                id: "mem_alert".to_string(),
                enabled: true,
                metric: "mem.usage".to_string(),
                fallback: None,
                gte: 92.0,
                enter: 2,
                exit: 5,
                anim: "intense".to_string(),
                prop: "builtin:mem_bar".to_string(),
                priority: 2,
            },
        ],
        tray_rotation_slots: vec![
            RotationSlot {
                label: "CPU + 电池/内存".to_string(),
                body_anim: BodyAnimBinding {
                    metric: "cpu.usage".to_string(),
                    fallback: None,
                    driver: PropDriver::Rate,
                    levels: [40.0, 80.0],
                    fps_range: [0.5, 2.0],
                },
                held_prop: HeldPropBinding {
                    enabled: true,
                    metric: "battery.level".to_string(),
                    fallback: Some("mem.usage".to_string()),
                    prop: "builtin:battery".to_string(),
                    driver: PropDriver::Level,
                    levels: vec![30.0, 60.0, 85.0],
                },
            },
            RotationSlot {
                label: "内存 + 磁盘".to_string(),
                body_anim: BodyAnimBinding {
                    metric: "mem.usage".to_string(),
                    fallback: None,
                    driver: PropDriver::Level,
                    levels: [60.0, 85.0],
                    fps_range: [0.5, 2.0],
                },
                held_prop: HeldPropBinding {
                    enabled: true,
                    metric: "disk.usage".to_string(),
                    fallback: Some("net.speed".to_string()),
                    prop: "builtin:disk".to_string(),
                    driver: PropDriver::Rate,
                    levels: vec![30.0, 70.0],
                },
            },
            RotationSlot {
                label: "网络".to_string(),
                body_anim: BodyAnimBinding {
                    metric: "net.speed".to_string(),
                    fallback: Some("cpu.usage".to_string()),
                    driver: PropDriver::Rate,
                    levels: [10.0, 50.0],
                    fps_range: [0.5, 2.0],
                },
                held_prop: HeldPropBinding {
                    enabled: true,
                    metric: "net.speed".to_string(),
                    fallback: None,
                    prop: "builtin:bolt".to_string(),
                    driver: PropDriver::Rate,
                    levels: vec![10.0, 50.0],
                },
            },
        ],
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
    fn preset_profiles_include_all_three_modes_and_lookup_works() {
        let all = preset_profiles();
        assert_eq!(all.len(), 3);
        assert_eq!(preset_by_id("daily_balanced").unwrap().tray_mode, TrayMode::AutoParallel);
        assert_eq!(preset_by_id("gaming_ai").unwrap().tray_bindings.body_anim.metric, "gpu.usage");
        assert_eq!(preset_by_id("quiet_office").unwrap().tray_mode, TrayMode::AutoRotate);
        assert!(preset_by_id("unknown").is_none());
    }
}
