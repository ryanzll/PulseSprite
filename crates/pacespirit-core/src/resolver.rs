use crate::bindings::{
    resolve_metric, AlertRule, BindingProfile, BodyAnimBinding, HeldPropBinding, MoodTintLevel,
    TrayMode,
};
use pacespirit_telemetry::TelemetrySnapshot;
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
    pub prop: String,
    pub target_fps: f64,
    pub speed_multiplier: f64,
    pub active_alert_id: Option<String>,
    pub rotation_slot_index: usize,
    pub rotation_slot_count: usize,
    pub status_desc: String,
    pub visual_switched: bool,
}

impl Default for ResolvedVisual {
    fn default() -> Self {
        Self {
            state: "calm".to_string(),
            mood_tint: MoodTintLevel::Normal,
            prop: "builtin:none".to_string(),
            target_fps: 2.0,
            speed_multiplier: 1.0,
            active_alert_id: None,
            rotation_slot_index: 0,
            rotation_slot_count: 1,
            status_desc: "初始化".to_string(),
            visual_switched: true,
        }
    }
}

pub struct BindingResolver {
    profile: BindingProfile,
    channels: BTreeMap<String, HysteresisChannel>,
    rotation_slot: usize,
    last_rotation_ms: Option<u64>,
    last_visual_key: Option<(String, MoodTintLevel, String)>,
    last_output: ResolvedVisual,
}

impl BindingResolver {
    pub fn new(profile: BindingProfile) -> Self {
        let mut resolver = Self {
            profile,
            channels: BTreeMap::new(),
            rotation_slot: 0,
            last_rotation_ms: None,
            last_visual_key: None,
            last_output: ResolvedVisual::default(),
        };
        resolver.sync_channels();
        resolver
    }

    pub fn profile(&self) -> &BindingProfile {
        &self.profile
    }

    pub fn set_profile(&mut self, mut profile: BindingProfile) {
        profile.rotation_interval_sec = profile.rotation_interval_sec.clamp(4.0, 6.0);
        self.profile = profile;
        self.rotation_slot = 0;
        self.last_rotation_ms = None;
        self.sync_channels();
    }

    pub fn channel_states(&self) -> &BTreeMap<String, HysteresisChannel> {
        &self.channels
    }

    pub fn last_output(&self) -> &ResolvedVisual {
        &self.last_output
    }

    fn sync_channels(&mut self) {
        let mut next = BTreeMap::new();
        for rule in &self.profile.alerts {
            let existing = self.channels.get(&rule.id).cloned().unwrap_or_default();
            next.insert(rule.id.clone(), existing);
        }
        self.channels = next;
    }

    fn update_hysteresis(&mut self, snapshot: &TelemetrySnapshot) {
        for rule in &self.profile.alerts {
            let ch = self.channels.entry(rule.id.clone()).or_default();
            if !rule.enabled {
                *ch = HysteresisChannel::default();
                continue;
            }
            let is_over = resolve_metric(snapshot, &rule.metric, rule.fallback.as_deref())
                .is_some_and(|(_, m)| m.value >= rule.gte);

            let enter_req = rule.enter.max(1);
            let exit_req = rule.exit.max(1);

            if !ch.active {
                if is_over {
                    ch.enter_count += 1;
                    ch.exit_count = 0;
                    if ch.enter_count >= enter_req {
                        ch.active = true;
                        ch.enter_count = enter_req;
                    }
                } else {
                    ch.enter_count = 0;
                }
            } else if !is_over {
                ch.exit_count += 1;
                ch.enter_count = 0;
                if ch.exit_count >= exit_req {
                    ch.active = false;
                    ch.exit_count = 0;
                }
            } else {
                ch.exit_count = 0;
            }
        }
    }

    fn active_alert(&self) -> Option<&AlertRule> {
        self.profile
            .alerts
            .iter()
            .enumerate()
            .filter(|(_, r)| r.enabled && self.channels.get(&r.id).is_some_and(|c| c.active))
            .min_by_key(|(idx, r)| (r.priority, *idx))
            .map(|(_, r)| r)
    }

    fn evaluate_mood(&self, snapshot: &TelemetrySnapshot) -> MoodTintLevel {
        let mood = &self.profile.tray_bindings.mood_tint;
        if !mood.enabled {
            return MoodTintLevel::Normal;
        }
        let Some((_, m)) = resolve_metric(snapshot, &mood.metric, mood.fallback.as_deref()) else {
            return MoodTintLevel::Normal;
        };
        if m.value >= mood.levels[1] {
            MoodTintLevel::Hot
        } else if m.value >= mood.levels[0] {
            MoodTintLevel::Warm
        } else {
            MoodTintLevel::Normal
        }
    }

    fn evaluate_body(
        &self,
        snapshot: &TelemetrySnapshot,
        binding: &BodyAnimBinding,
    ) -> (String, f64, String) {
        let Some((used_key, m)) =
            resolve_metric(snapshot, &binding.metric, binding.fallback.as_deref())
        else {
            return (
                "calm".to_string(),
                binding.fps_range[0].clamp(0.5, 4.0),
                format!("{}: N/A", binding.metric),
            );
        };

        let state = if m.value >= binding.levels[1] {
            "intense"
        } else if m.value >= binding.levels[0] {
            "active"
        } else {
            "calm"
        };

        let lo = binding.fps_range[0].clamp(0.5, 4.0);
        let hi = binding.fps_range[1].clamp(lo, 4.0);
        let target_fps = (lo + m.ratio.clamp(0.0, 1.0) * (hi - lo)).clamp(0.5, 4.0);
        let fb_tag = if used_key != binding.metric {
            format!("(降级->{used_key})")
        } else {
            String::new()
        };
        let desc = format!("{used_key}{fb_tag} {:.0}{}", m.value, m.unit);
        (state.to_string(), target_fps, desc)
    }

    fn evaluate_prop(&self, snapshot: &TelemetrySnapshot, binding: &HeldPropBinding) -> String {
        if !binding.enabled {
            return "builtin:none".to_string();
        }
        if resolve_metric(snapshot, &binding.metric, binding.fallback.as_deref()).is_none() {
            return "builtin:none".to_string();
        }
        binding.prop.clone()
    }

    pub fn process_telemetry(&mut self, snapshot: &TelemetrySnapshot, now_ms: u64) -> ResolvedVisual {
        self.update_hysteresis(snapshot);

        let mut mood_tint = self.evaluate_mood(snapshot);
        let slot_count = self.profile.tray_rotation_slots.len().max(1);

        let (state, prop, target_fps, active_alert_id, status_desc) =
            if let Some(alert) = self.active_alert().cloned() {
                self.rotation_slot = 0;
                self.last_rotation_ms = Some(now_ms);
                if alert.anim == "hot" {
                    mood_tint = MoodTintLevel::Hot;
                }
                let reading_desc =
                    resolve_metric(snapshot, &alert.metric, alert.fallback.as_deref())
                        .map(|(k, m)| format!("{k} {:.0}{}", m.value, m.unit))
                        .unwrap_or_else(|| alert.metric.clone());
                (
                    alert.anim.clone(),
                    alert.prop.clone(),
                    4.0,
                    Some(alert.id.clone()),
                    format!("告警抢占 [{}]: {}", alert.id, reading_desc),
                )
            } else {
                match self.profile.tray_mode {
                    TrayMode::Pinned => {
                        self.last_rotation_ms = None;
                        (
                            self.profile.pinned_state.clone(),
                            self.profile.pinned_prop.clone(),
                            2.0,
                            None,
                            format!("固定状态 ({})", self.profile.pinned_state),
                        )
                    }
                    TrayMode::PriorityOnly => {
                        self.last_rotation_ms = None;
                        let (st, fps, desc) =
                            self.evaluate_body(snapshot, &self.profile.tray_bindings.body_anim);
                        (
                            st,
                            "builtin:none".to_string(),
                            fps,
                            None,
                            format!("仅主指标 ({desc})"),
                        )
                    }
                    TrayMode::AutoParallel => {
                        self.last_rotation_ms = None;
                        let (st, fps, desc) =
                            self.evaluate_body(snapshot, &self.profile.tray_bindings.body_anim);
                        let pr = self.evaluate_prop(snapshot, &self.profile.tray_bindings.held_prop);
                        (
                            st,
                            pr.clone(),
                            fps,
                            None,
                            format!("并行 ({desc} + {pr})"),
                        )
                    }
                    TrayMode::AutoRotate => {
                        let interval_ms =
                            (self.profile.rotation_interval_sec.clamp(4.0, 6.0) * 1000.0) as u64;
                        match self.last_rotation_ms {
                            None => self.last_rotation_ms = Some(now_ms),
                            Some(prev) if now_ms.saturating_sub(prev) >= interval_ms => {
                                self.rotation_slot = (self.rotation_slot + 1) % slot_count;
                                self.last_rotation_ms = Some(now_ms);
                            }
                            _ => {}
                        }

                        if let Some(slot) = self
                            .profile
                            .tray_rotation_slots
                            .get(self.rotation_slot % slot_count)
                        {
                            let (st, fps, desc) = self.evaluate_body(snapshot, &slot.body_anim);
                            let pr = self.evaluate_prop(snapshot, &slot.held_prop);
                            (
                                st,
                                pr,
                                fps,
                                None,
                                format!(
                                    "轮播[{}/{}] {}: {}",
                                    (self.rotation_slot % slot_count) + 1,
                                    slot_count,
                                    slot.label,
                                    desc
                                ),
                            )
                        } else {
                            let (st, fps, desc) = self
                                .evaluate_body(snapshot, &self.profile.tray_bindings.body_anim);
                            (st, "builtin:none".to_string(), fps, None, desc)
                        }
                    }
                }
            };

        let speed_multiplier = (target_fps / 2.0).clamp(0.25, 2.0);
        let key = (state.clone(), mood_tint, prop.clone());
        let visual_switched = self
            .last_visual_key
            .as_ref()
            .is_none_or(|prev| prev != &key);
        self.last_visual_key = Some(key);

        let out = ResolvedVisual {
            state,
            mood_tint,
            prop,
            target_fps,
            speed_multiplier,
            active_alert_id,
            rotation_slot_index: self.rotation_slot % slot_count,
            rotation_slot_count: slot_count,
            status_desc,
            visual_switched,
        };
        self.last_output = out.clone();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::{preset_daily_balanced, preset_gaming_ai};
    use pacespirit_telemetry::{RawTelemetrySample, TelemetrySnapshot};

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
            fan_rpm: fan.map(|v| (v, "test".to_string())),
            ..Default::default()
        })
    }

    #[test]
    fn fallback_chain_switches_cleanly_when_primary_unavailable() {
        let mut resolver = BindingResolver::new(preset_gaming_ai());
        // gpu.usage is unavailable, should fall back to cpu.usage (75% -> intense)
        let snap = make_snap(75.0, None, 50.0, None, None);
        let res = resolver.process_telemetry(&snap, 0);
        assert_eq!(res.state, "intense");
        assert!(res.status_desc.contains("降级->cpu.usage"));
    }

    #[test]
    fn hysteresis_requires_2_enter_and_5_exit_with_priority_preemption() {
        let mut resolver = BindingResolver::new(preset_daily_balanced());

        // 1st high temp sample -> NOT active yet
        let hot = make_snap(20.0, None, 40.0, Some(84.0), Some(3200));
        let r1 = resolver.process_telemetry(&hot, 1000);
        assert_eq!(r1.active_alert_id, None);

        // 2nd consecutive sample -> BOTH hot_alert (prio 1) and fan_alert (prio 2) enter; prio 1 wins
        let r2 = resolver.process_telemetry(&hot, 2000);
        assert_eq!(r2.active_alert_id.as_deref(), Some("hot_alert"));
        assert_eq!(r2.state, "hot");
        assert_eq!(r2.mood_tint, MoodTintLevel::Hot);

        // Drop temp & fan for 4 samples -> still locked active (need 5 to exit)
        let cool = make_snap(20.0, None, 40.0, Some(50.0), Some(1000));
        for i in 1..=4 {
            let r = resolver.process_telemetry(&cool, 2000 + i * 1000);
            assert_eq!(r.active_alert_id.as_deref(), Some("hot_alert"));
        }

        // 5th cool sample -> exits alert!
        let r_exit = resolver.process_telemetry(&cool, 7000);
        assert_eq!(r_exit.active_alert_id, None);
        assert_eq!(r_exit.state, "calm");
    }

    #[test]
    fn dual_clock_rotation_advances_every_5s_and_preserves_frame_on_speed_change() {
        let mut profile = preset_daily_balanced();
        profile.tray_mode = TrayMode::AutoRotate;
        profile.rotation_interval_sec = 5.0;
        let mut resolver = BindingResolver::new(profile);

        let s1 = make_snap(10.0, Some(15.0), 40.0, Some(45.0), None);
        let r0 = resolver.process_telemetry(&s1, 0);
        assert_eq!(r0.rotation_slot_index, 0);
        assert!(r0.visual_switched);

        // Pure speed change within same state ("calm") -> visual_switched == false
        let s2 = make_snap(25.0, Some(15.0), 40.0, Some(45.0), None);
        let r_speed = resolver.process_telemetry(&s2, 2000);
        assert_eq!(r_speed.rotation_slot_index, 0);
        assert!(!r_speed.visual_switched);
        assert!(r_speed.target_fps > r0.target_fps);

        // Advance past 5000ms -> slot advances to 1
        let r_rot = resolver.process_telemetry(&s2, 5100);
        assert_eq!(r_rot.rotation_slot_index, 1);
        assert!(r_rot.visual_switched);
    }
}
