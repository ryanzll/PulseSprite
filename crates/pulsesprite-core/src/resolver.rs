use crate::availability::UnavailablePolicy;
use crate::bindings::{resolve_metric, BindingProfile, BodyAnimBinding, FillStyle, MoodTintLevel, TrayMode};
use crate::compositor::{normalize_hex_color, parse_hex_rgb, STATE_HIDDEN, STATE_STATIC_PREFIX};
use crate::scene::TintCurveMode;
use pulsesprite_telemetry::TelemetrySnapshot;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct HysteresisChannel {
    pub active: bool,
    pub enter_count: u32,
    pub exit_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ResolvedVisual {
    pub state: String,
    pub mood_tint: MoodTintLevel,
    #[serde(default)]
    pub tint_color: Option<String>,
    #[serde(default)]
    pub tint_strength: f32,
    pub fill_style: FillStyle,
    pub fill_level: u8,
    pub fill_ratio: f64,
    pub fill_color: String,
    pub target_fps: f64,
    pub speed_multiplier: f64,
    pub status_desc: String,
    pub visual_switched: bool,
    /// The body animation's metric cannot be read (drawn per the unavailable policy).
    #[serde(default)]
    pub body_unavailable: bool,
    /// The fill gauge's metric cannot be read (never drawn).
    #[serde(default)]
    pub fill_unavailable: bool,
}

impl Default for ResolvedVisual {
    fn default() -> Self {
        Self {
            state: "calm".to_string(),
            mood_tint: MoodTintLevel::Normal,
            tint_color: None,
            tint_strength: 0.0,
            fill_style: FillStyle::Backdrop,
            fill_level: 0,
            fill_ratio: 0.0,
            fill_color: "#36d7cf".to_string(),
            target_fps: 2.0,
            speed_multiplier: 1.0,
            status_desc: "初始化".to_string(),
            visual_switched: true,
            body_unavailable: false,
            fill_unavailable: false,
        }
    }
}

pub struct BindingResolver {
    profile: BindingProfile,
    channels: BTreeMap<String, HysteresisChannel>,
    last_fill_level: Option<u8>,
    last_visual_key: Option<(String, MoodTintLevel, Option<String>, u8, FillStyle, u8, String)>,
    last_output: ResolvedVisual,
    policy: UnavailablePolicy,
}

impl BindingResolver {
    pub fn new(profile: BindingProfile) -> Self {
        Self {
            profile,
            channels: BTreeMap::new(),
            last_fill_level: None,
            last_visual_key: None,
            last_output: ResolvedVisual::default(),
            policy: UnavailablePolicy::default(),
        }
    }

    pub fn policy(&self) -> UnavailablePolicy {
        self.policy
    }

    pub fn set_policy(&mut self, policy: UnavailablePolicy) {
        self.policy = policy;
    }

    pub fn profile(&self) -> &BindingProfile {
        &self.profile
    }

    pub fn set_profile(&mut self, profile: BindingProfile) {
        self.profile = profile;
        self.last_fill_level = None;
    }

    pub fn channel_states(&self) -> &BTreeMap<String, HysteresisChannel> {
        &self.channels
    }

    pub fn last_output(&self) -> &ResolvedVisual {
        &self.last_output
    }

    fn evaluate_mood(&self, snapshot: &TelemetrySnapshot) -> (MoodTintLevel, Option<String>, f32) {
        let mood = &self.profile.tray_bindings.mood_tint;
        if !mood.enabled {
            return (MoodTintLevel::Normal, None, 0.0);
        }
        if self.profile.tray_bindings.fill_gauge.style == FillStyle::Body {
            return (MoodTintLevel::Normal, None, 0.0);
        }
        let Some((_, m)) = resolve_metric(snapshot, &mood.metric) else {
            return (MoodTintLevel::Normal, None, 0.0);
        };

        if !mood.stops.is_empty() {
            let mut valid: Vec<(f64, [f32; 3], f32)> = mood
                .stops
                .iter()
                .map(|s| {
                    let [r, g, b] = parse_hex_rgb(&s.color);
                    (
                        s.value,
                        [r as f32, g as f32, b as f32],
                        s.strength.clamp(0.0, 1.0),
                    )
                })
                .collect();
            valid.sort_by(|a, b| a.0.total_cmp(&b.0));

            let (rgb, strength, q_strength) = if mood.effective_mode() == TintCurveMode::Step {
                let pct = (m.ratio * 100.0).clamp(0.0, 100.0);
                let chosen = valid
                    .iter()
                    .copied()
                    .filter(|s| pct >= s.0)
                    .max_by(|a, b| a.0.total_cmp(&b.0))
                    .unwrap_or(valid[0]);
                let q = (chosen.2.clamp(0.0, 1.0) * 100.0).round() / 100.0;
                (chosen.1, chosen.2, q)
            } else {
                let pct = ((m.ratio * 100.0).clamp(0.0, 100.0) / 5.0).round() * 5.0;
                let (rgb, strength) = if pct <= valid[0].0 {
                    (valid[0].1, valid[0].2)
                } else if pct >= valid[valid.len() - 1].0 {
                    let last = valid[valid.len() - 1];
                    (last.1, last.2)
                } else {
                    let mut chosen = (valid[0].1, valid[0].2);
                    for pair in valid.windows(2) {
                        let a = pair[0];
                        let b = pair[1];
                        if pct <= b.0 {
                            let span = (b.0 - a.0).max(1e-9);
                            let t = ((pct - a.0) / span).clamp(0.0, 1.0) as f32;
                            let rgb = [
                                a.1[0] + (b.1[0] - a.1[0]) * t,
                                a.1[1] + (b.1[1] - a.1[1]) * t,
                                a.1[2] + (b.1[2] - a.1[2]) * t,
                            ];
                            let st = a.2 + (b.2 - a.2) * t;
                            chosen = (rgb, st);
                            break;
                        }
                    }
                    chosen
                };
                let q = (strength.clamp(0.0, 1.0) * 20.0).round() / 20.0;
                (rgb, strength, q)
            };

            let _ = strength;
            if q_strength <= 0.01 {
                return (MoodTintLevel::Normal, None, 0.0);
            }
            let r = rgb[0].round().clamp(0.0, 255.0) as u8;
            let g = rgb[1].round().clamp(0.0, 255.0) as u8;
            let b = rgb[2].round().clamp(0.0, 255.0) as u8;
            return (
                MoodTintLevel::Normal,
                Some(format!("#{r:02x}{g:02x}{b:02x}")),
                q_strength,
            );
        }

        let lvl = if m.value >= mood.levels[1] {
            MoodTintLevel::Hot
        } else if m.value >= mood.levels[0] {
            MoodTintLevel::Warm
        } else {
            MoodTintLevel::Normal
        };
        (lvl, None, 0.0)
    }

    fn evaluate_body(
        &self,
        snapshot: &TelemetrySnapshot,
        binding: &BodyAnimBinding,
    ) -> (String, f64, String, bool) {
        let Some((used_key, m)) = resolve_metric(snapshot, &binding.metric) else {
            let lowest = binding
                .stages
                .iter()
                .min_by(|a, b| a.min_value.total_cmp(&b.min_value))
                .map(|s| s.state.clone())
                .unwrap_or_else(|| "calm".to_string());
            let state = match self.policy {
                UnavailablePolicy::Hide => STATE_HIDDEN.to_string(),
                UnavailablePolicy::Static => format!("{STATE_STATIC_PREFIX}{lowest}"),
            };
            return (
                state,
                binding.fps_range[0].clamp(0.5, 10.0),
                format!("{}: N/A", binding.metric),
                true,
            );
        };

        let pct = (m.ratio * 100.0).clamp(0.0, 100.0);
        let has_linear = binding.linear_range.is_some()
            || binding.linear_states.as_ref().is_some_and(|v| !v.is_empty());
        let state: String = if has_linear {
            let [lo_pct, hi_pct] = binding.linear_range.unwrap_or([0.0, 100.0]);
            let progression: Vec<&str> = if let Some(lst) =
                binding.linear_states.as_ref().filter(|v| !v.is_empty())
            {
                lst.iter().map(|s| s.as_str()).collect()
            } else if !binding.stages.is_empty() {
                binding.stages.iter().map(|s| s.state.as_str()).collect()
            } else {
                vec!["calm", "active", "intense"]
            };
            let r_lin = if (hi_pct - lo_pct).abs() > 1e-6 {
                ((pct - lo_pct) / (hi_pct - lo_pct)).clamp(0.0, 1.0)
            } else if pct >= lo_pct {
                1.0
            } else {
                0.0
            };
            let idx = ((r_lin * (progression.len().saturating_sub(1) as f64)).round() as usize)
                .min(progression.len().saturating_sub(1));
            progression[idx].to_string()
        } else if !binding.stages.is_empty() {
            binding
                .stages
                .iter()
                .filter(|s| pct >= s.min_value)
                .max_by(|a, b| a.min_value.total_cmp(&b.min_value))
                .or_else(|| {
                    binding
                        .stages
                        .iter()
                        .min_by(|a, b| a.min_value.total_cmp(&b.min_value))
                })
                .map(|s| s.state.clone())
                .unwrap_or_else(|| "calm".to_string())
        } else if pct >= binding.levels[1] {
            "intense".to_string()
        } else if pct >= binding.levels[0] {
            "active".to_string()
        } else {
            "calm".to_string()
        };

        let lo = binding.fps_range[0].clamp(0.5, 10.0);
        let hi = binding.fps_range[1].clamp(lo, 10.0);
        let target_fps = (lo + m.ratio.clamp(0.0, 1.0) * (hi - lo)).clamp(0.5, 10.0);
        let desc = format!("{used_key} {:.0}{}", m.value, m.unit);
        (state, target_fps, desc, false)
    }

    /// Returns (style, level, ratio, color, desc, unavailable).
    fn evaluate_fill(
        &mut self,
        snapshot: &TelemetrySnapshot,
    ) -> (FillStyle, u8, f64, String, String, bool) {
        let fill = &self.profile.tray_bindings.fill_gauge;
        let color = normalize_hex_color(&fill.color);
        if fill.style == FillStyle::None {
            self.last_fill_level = Some(0);
            return (FillStyle::None, 0, 0.0, color, String::new(), false);
        }

        let Some((used_key, m)) = resolve_metric(snapshot, &fill.metric)
        else {
            // Any gauge height would look like a reading, so it is not drawn under either policy.
            self.last_fill_level = None;
            return (
                FillStyle::None,
                0,
                0.0,
                color,
                format!("{}: N/A", fill.metric),
                true,
            );
        };

        let lo = fill.range[0];
        let hi = fill.range[1];
        let ratio = if fill.use_global_scale {
            m.ratio.clamp(0.0, 1.0)
        } else if hi > lo {
            ((m.value - lo) / (hi - lo)).clamp(0.0, 1.0)
        } else {
            m.ratio.clamp(0.0, 1.0)
        };

        let raw_level = (ratio * 8.0).round().clamp(0.0, 8.0) as u8;
        let level = if let Some(prev) = self.last_fill_level {
            if raw_level == prev {
                prev
            } else if raw_level > prev {
                let threshold = ((prev as f64 + 0.5) / 8.0) + 0.03;
                if ratio >= 1.0 || ratio >= threshold {
                    raw_level
                } else {
                    prev
                }
            } else {
                let threshold = ((prev as f64 - 0.5) / 8.0) - 0.03;
                if ratio <= 0.0 || ratio <= threshold {
                    raw_level
                } else {
                    prev
                }
            }
        } else {
            raw_level
        };
        self.last_fill_level = Some(level);

        let desc = format!("{used_key} {:.0}{}", m.value, m.unit);
        (fill.style, level, ratio, color, desc, false)
    }

    pub fn process_telemetry(&mut self, snapshot: &TelemetrySnapshot, _now_ms: u64) -> ResolvedVisual {
        let (mood_tint, tint_color, tint_strength) = self.evaluate_mood(snapshot);
        let tint_strength_pct = (tint_strength * 100.0).round().clamp(0.0, 100.0) as u8;

        let (state, fill_style, fill_level, fill_ratio, fill_color, target_fps, status_desc, body_unavailable, fill_unavailable) =
            match self.profile.tray_mode {
                TrayMode::Pinned => {
                    let style = self.profile.tray_bindings.fill_gauge.style;
                    let level = if style == FillStyle::None {
                        0
                    } else {
                        self.profile.pinned_fill_level.min(8)
                    };
                    let color = normalize_hex_color(&self.profile.tray_bindings.fill_gauge.color);
                    let ratio = level as f64 / 8.0;
                    self.last_fill_level = Some(level);
                    let state = self.profile.pinned_state.clone();
                    let desc = if style == FillStyle::None {
                        format!("固定预览 ({state})")
                    } else {
                        format!("固定预览 ({state}, 水位 {level}/8)")
                    };
                    (state, style, level, ratio, color, 2.0, desc, false, false)
                }
                TrayMode::AutoParallel | TrayMode::AutoRotate | TrayMode::PriorityOnly => {
                    let (st, fps, body_desc, body_na) =
                        self.evaluate_body(snapshot, &self.profile.tray_bindings.body_anim);
                    let (f_style, f_level, f_ratio, f_color, fill_desc, fill_na) =
                        self.evaluate_fill(snapshot);
                    let desc = if fill_desc.is_empty() {
                        body_desc
                    } else {
                        format!("{body_desc} | 水位 {fill_desc}")
                    };
                    (st, f_style, f_level, f_ratio, f_color, fps, desc, body_na, fill_na)
                }
            };

        let speed_multiplier = (target_fps / 2.0).clamp(0.25, 5.0);
        let key = (
            state.clone(),
            mood_tint,
            tint_color.clone(),
            tint_strength_pct,
            fill_style,
            fill_level,
            fill_color.clone(),
        );
        let visual_switched = self
            .last_visual_key
            .as_ref()
            .is_none_or(|prev| prev != &key);
        self.last_visual_key = Some(key);

        let out = ResolvedVisual {
            state,
            mood_tint,
            tint_color,
            tint_strength,
            fill_style,
            fill_level,
            fill_ratio,
            fill_color,
            target_fps,
            speed_multiplier,
            status_desc,
            visual_switched,
            body_unavailable,
            fill_unavailable,
        };
        self.last_output = out.clone();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::{preset_daily_balanced, preset_gaming_ai};
    use pulsesprite_telemetry::{RawTelemetrySample, TelemetrySnapshot};

    fn make_snap(
        cpu: f64,
        gpu: Option<f64>,
        mem: f64,
        temp_cpu: Option<f64>,
        fan: Option<u32>,
    ) -> TelemetrySnapshot {
        TelemetrySnapshot::from_raw(RawTelemetrySample {
            timestamp: 1,
            platform: "windows".to_string(),
            cpu_usage: Some((cpu, "test".to_string())),
            gpu_usage: gpu.map(|v| (v, "test".to_string())),
            memory: Some((mem * 100.0, 10_000.0, mem, "test".to_string())),
            temp_cpu_c: temp_cpu.map(|v| (v, "test".to_string())),
            fan_cpu_rpm: fan.map(|v| (v, "test".to_string())),
            ..Default::default()
        })
    }

    #[test]
    fn unavailable_metrics_hide_by_default_without_substituting_other_metrics() {
        let mut resolver = BindingResolver::new(preset_gaming_ai());
        // gpu.usage & fan.cpu unavailable: no substitution; body hidden, gauge not drawn.
        let snap = make_snap(75.0, None, 50.0, None, None);
        let res = resolver.process_telemetry(&snap, 0);
        assert_eq!(res.state, STATE_HIDDEN);
        assert!(res.body_unavailable && res.fill_unavailable);
        assert_eq!(res.fill_style, FillStyle::None);
        assert_eq!(res.fill_level, 0);
        assert!(res.status_desc.contains("gpu.usage: N/A"));
        assert!(res.status_desc.contains("fan.cpu: N/A"));
        assert!(!res.status_desc.contains("降级"));
        assert_eq!(res.mood_tint, MoodTintLevel::Normal);
    }

    #[test]
    fn unavailable_metrics_static_freezes_body_and_still_skips_gauge() {
        let mut resolver = BindingResolver::new(preset_gaming_ai());
        resolver.set_policy(UnavailablePolicy::Static);
        let snap = make_snap(75.0, None, 50.0, None, None);
        let res = resolver.process_telemetry(&snap, 0);
        assert_eq!(res.state, format!("{STATE_STATIC_PREFIX}calm"));
        assert!(res.body_unavailable);
        assert_eq!(res.fill_style, FillStyle::None);
        assert_eq!(res.mood_tint, MoodTintLevel::Normal);
        assert!(res.tint_color.is_none());
    }

    #[test]
    fn available_metric_after_unavailable_restores_normal_output() {
        let mut resolver = BindingResolver::new(preset_gaming_ai());
        let bad = make_snap(75.0, None, 50.0, None, None);
        resolver.process_telemetry(&bad, 0);
        let good = make_snap(20.0, Some(80.0), 40.0, Some(50.0), Some(2150));
        let r = resolver.process_telemetry(&good, 1000);
        assert_eq!(r.state, "intense");
        assert!(!r.body_unavailable && !r.fill_unavailable);
        assert_eq!(r.fill_level, 4);
    }

    #[test]
    fn high_metrics_do_not_trigger_alert_preemption_and_preserves_three_channels() {
        let mut profile = preset_gaming_ai();
        profile.tray_bindings.mood_tint.metric = "temp.cpu".to_string();
        let mut resolver = BindingResolver::new(profile);
        // temp_cpu = 84 -> mood Warm/Hot via temp.gpu, while fan.cpu 2150 maps to [800, 3500]
        // (2150 - 800) / 2700 = 0.5 -> fill_level = 4; cpu/gpu drive body state normally without alert override.
        let hot = make_snap(20.0, Some(15.0), 40.0, Some(84.0), Some(2150));
        let r = resolver.process_telemetry(&hot, 1000);
        assert_eq!(r.state, "calm");
        assert_eq!(r.mood_tint, MoodTintLevel::Hot);
        assert_eq!(r.fill_style, FillStyle::Backdrop);
        assert_eq!(r.fill_level, 4);
        assert_eq!(r.fill_color, "#a78bfa");
    }

    #[test]
    fn fill_quantization_uses_deadband_and_preserves_frame_on_pure_fps_change() {
        let mut resolver = BindingResolver::new(preset_daily_balanced());

        let s1 = make_snap(10.0, Some(15.0), 50.0, Some(45.0), None);
        let r0 = resolver.process_telemetry(&s1, 0);
        assert_eq!(r0.fill_level, 4);
        assert!(r0.visual_switched);

        // Slight mem jitter within deadband (50% -> 57%, 0.57 < 4.5/8 + 0.03 = 0.5925) keeps fill_level = 4
        // while higher CPU raises target_fps cleanly -> visual_switched == false
        let s2 = make_snap(25.0, Some(15.0), 57.0, Some(45.0), None);
        let r_speed = resolver.process_telemetry(&s2, 2000);
        assert_eq!(r_speed.fill_level, 4);
        assert!(!r_speed.visual_switched);
        assert!(r_speed.target_fps > r0.target_fps);

        // Large jump to 88% -> crosses deadband, switches fill_level to 7
        let s3 = make_snap(25.0, Some(15.0), 88.0, Some(45.0), None);
        let r_jump = resolver.process_telemetry(&s3, 3000);
        assert_eq!(r_jump.fill_level, 7);
        assert!(r_jump.visual_switched);
    }

    #[test]
    fn pinned_mode_uses_pinned_state_and_pinned_fill_level() {
        let mut profile = preset_daily_balanced();
        profile.tray_mode = TrayMode::Pinned;
        profile.pinned_state = "active".to_string();
        profile.pinned_fill_level = 6;
        profile.tray_bindings.fill_gauge.style = FillStyle::Body;
        let mut resolver = BindingResolver::new(profile);

        let s1 = make_snap(5.0, None, 10.0, Some(40.0), None);
        let r = resolver.process_telemetry(&s1, 0);
        assert_eq!(r.state, "active");
        assert_eq!(r.fill_style, FillStyle::Body);
        assert_eq!(r.fill_level, 6);
        assert!(r.status_desc.contains("固定预览"));
    }

    #[test]
    fn multi_stop_mood_tint_and_global_scale_work() {
        let mut profile = preset_daily_balanced();
        profile.tray_bindings.mood_tint.enabled = true;
        profile.tray_bindings.mood_tint.metric = "cpu.usage".to_string();
        profile.tray_bindings.mood_tint.stops = vec![
            crate::scene::TintStopDef {
                value: 0.0,
                color: "#00ff00".to_string(),
                strength: 0.0,
            },
            crate::scene::TintStopDef {
                value: 100.0,
                color: "#0000ff".to_string(),
                strength: 0.8,
            },
        ];
        profile.tray_bindings.fill_gauge.metric = "temp.cpu".to_string();
        profile.tray_bindings.fill_gauge.use_global_scale = true;

        let mut resolver = BindingResolver::new(profile);
        // temp_cpu = 65 -> default normalize_temp_c(65) = (65-30)/70 = 0.5 -> fill_level = 4
        let snap = make_snap(50.0, None, 20.0, Some(65.0), None);
        let r = resolver.process_telemetry(&snap, 0);
        assert_eq!(r.fill_level, 4);
        assert_eq!(r.tint_color.as_deref(), Some("#008080"));
        assert!((r.tint_strength - 0.4).abs() < 0.01);
    }

    #[test]
    fn custom_body_stages_select_expected_state_across_ratios() {
        let mut profile = preset_daily_balanced();
        profile.tray_bindings.body_anim.stages = vec![
            crate::bindings::BodyStageDef {
                min_value: 0.0,
                state: "calm".to_string(),
            },
            crate::bindings::BodyStageDef {
                min_value: 25.0,
                state: "active".to_string(),
            },
            crate::bindings::BodyStageDef {
                min_value: 60.0,
                state: "fan".to_string(),
            },
            crate::bindings::BodyStageDef {
                min_value: 85.0,
                state: "hot".to_string(),
            },
        ];
        let mut resolver = BindingResolver::new(profile.clone());

        assert_eq!(
            resolver
                .process_telemetry(&make_snap(10.0, None, 20.0, None, None), 0)
                .state,
            "calm"
        );
        assert_eq!(
            resolver
                .process_telemetry(&make_snap(40.0, None, 20.0, None, None), 100)
                .state,
            "active"
        );
        assert_eq!(
            resolver
                .process_telemetry(&make_snap(72.0, None, 20.0, None, None), 200)
                .state,
            "fan"
        );
        assert_eq!(
            resolver
                .process_telemetry(&make_snap(92.0, None, 20.0, None, None), 300)
                .state,
            "hot"
        );

        // Auto linear range [20, 80] across calm -> active -> intense
        profile.tray_bindings.body_anim.stages.clear();
        profile.tray_bindings.body_anim.linear_range = Some([20.0, 80.0]);
        let mut lin_resolver = BindingResolver::new(profile);
        assert_eq!(
            lin_resolver
                .process_telemetry(&make_snap(20.0, None, 20.0, None, None), 0)
                .state,
            "calm"
        );
        assert_eq!(
            lin_resolver
                .process_telemetry(&make_snap(50.0, None, 20.0, None, None), 100)
                .state,
            "active"
        );
        assert_eq!(
            lin_resolver
                .process_telemetry(&make_snap(85.0, None, 20.0, None, None), 200)
                .state,
            "intense"
        );

        // Subset & reversed linear_states + descending linear_range [80, 20]
        let mut p_sub = preset_daily_balanced();
        p_sub.tray_bindings.body_anim.linear_range = Some([20.0, 80.0]);
        p_sub.tray_bindings.body_anim.linear_states =
            Some(vec!["active".to_string(), "intense".to_string()]);
        let mut sub_res = BindingResolver::new(p_sub);
        assert_eq!(
            sub_res
                .process_telemetry(&make_snap(20.0, None, 20.0, None, None), 0)
                .state,
            "active"
        );
        assert_eq!(
            sub_res
                .process_telemetry(&make_snap(80.0, None, 20.0, None, None), 100)
                .state,
            "intense"
        );

        let mut p_rev = preset_daily_balanced();
        p_rev.tray_bindings.body_anim.linear_range = Some([80.0, 20.0]);
        p_rev.tray_bindings.body_anim.linear_states = Some(vec![
            "intense".to_string(),
            "active".to_string(),
            "calm".to_string(),
        ]);
        let mut rev_res = BindingResolver::new(p_rev);
        assert_eq!(
            rev_res
                .process_telemetry(&make_snap(80.0, None, 20.0, None, None), 0)
                .state,
            "intense"
        );
        assert_eq!(
            rev_res
                .process_telemetry(&make_snap(50.0, None, 20.0, None, None), 100)
                .state,
            "active"
        );
        assert_eq!(
            rev_res
                .process_telemetry(&make_snap(20.0, None, 20.0, None, None), 200)
                .state,
            "calm"
        );
    }

    #[test]
    fn body_fill_suppresses_mood_tint_without_mutating_stops() {
        let mut profile = preset_daily_balanced();
        profile.tray_bindings.mood_tint.enabled = true;
        profile.tray_bindings.mood_tint.metric = "gpu.usage".to_string();
        profile.tray_bindings.mood_tint.stops = vec![
            crate::scene::TintStopDef {
                value: 0.0,
                color: "#36d7cf".to_string(),
                strength: 0.0,
            },
            crate::scene::TintStopDef {
                value: 10.0,
                color: "#ffbe26".to_string(),
                strength: 0.55,
            },
        ];
        profile.tray_bindings.fill_gauge.style = FillStyle::Body;

        let mut resolver = BindingResolver::new(profile.clone());
        let snap = make_snap(22.0, Some(34.0), 56.0, Some(45.0), None);
        let suppressed = resolver.process_telemetry(&snap, 0);
        assert_eq!(suppressed.mood_tint, MoodTintLevel::Normal);
        assert_eq!(suppressed.tint_color, None);
        assert_eq!(suppressed.tint_strength, 0.0);
        assert_eq!(resolver.profile().tray_bindings.mood_tint.stops.len(), 2);

        profile.tray_bindings.fill_gauge.style = FillStyle::Backdrop;
        resolver.set_profile(profile);
        let active = resolver.process_telemetry(&snap, 100);
        assert!(active.tint_color.is_some());
        assert!(active.tint_strength > 0.5);
    }

    #[test]
    fn step_mode_mood_tint_holds_threshold_color_without_interpolating() {
        let mut profile = preset_daily_balanced();
        profile.tray_bindings.fill_gauge.style = FillStyle::Backdrop;
        profile.tray_bindings.mood_tint.enabled = true;
        profile.tray_bindings.mood_tint.metric = "gpu.usage".to_string();
        profile.tray_bindings.mood_tint.mode = Some(TintCurveMode::Step);
        profile.tray_bindings.mood_tint.stops = vec![
            crate::scene::TintStopDef {
                value: 0.0,
                color: "#36d7cf".to_string(),
                strength: 0.0,
            },
            crate::scene::TintStopDef {
                value: 10.0,
                color: "#ffbe26".to_string(),
                strength: 0.55,
            },
            crate::scene::TintStopDef {
                value: 100.0,
                color: "#ff4430".to_string(),
                strength: 0.85,
            },
        ];

        let mut resolver = BindingResolver::new(profile);
        let r9 = resolver.process_telemetry(&make_snap(20.0, Some(9.0), 40.0, None, None), 0);
        assert_eq!(r9.tint_color, None);
        assert_eq!(r9.tint_strength, 0.0);

        let r10 = resolver.process_telemetry(&make_snap(20.0, Some(10.0), 40.0, None, None), 100);
        assert_eq!(r10.tint_color.as_deref(), Some("#ffbe26"));
        assert!((r10.tint_strength - 0.55).abs() < 0.01);

        let r34 = resolver.process_telemetry(&make_snap(20.0, Some(34.0), 40.0, None, None), 200);
        assert_eq!(r34.tint_color.as_deref(), Some("#ffbe26"));
        assert!((r34.tint_strength - 0.55).abs() < 0.01);

        let r99 = resolver.process_telemetry(&make_snap(20.0, Some(99.0), 40.0, None, None), 300);
        assert_eq!(r99.tint_color.as_deref(), Some("#ffbe26"));
        assert!((r99.tint_strength - 0.55).abs() < 0.01);

        let r100 = resolver.process_telemetry(&make_snap(20.0, Some(100.0), 40.0, None, None), 400);
        assert_eq!(r100.tint_color.as_deref(), Some("#ff4430"));
        assert!((r100.tint_strength - 0.85).abs() < 0.01);
    }
}
