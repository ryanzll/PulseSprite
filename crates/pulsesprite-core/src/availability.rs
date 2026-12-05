//! Honest "metric unavailable" handling: policy, transient-failure hold, bound-metric
//! discovery and the tray warning badge.

use crate::bindings::{BindingProfile, FillStyle, TrayMode};
use crate::compositor::RgbaImage;
use crate::scene::{SceneDef, SceneLayerKind, ScenePackOverride, TintPalette};
use pulsesprite_telemetry::{MetricReading, TelemetrySnapshot};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Consecutive failed samples tolerated (last good value is held) before a metric that was
/// previously readable is reported as unavailable.
pub const HOLD_SAMPLES: u32 = 3;

/// What to draw for an effect whose bound metric cannot be read.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum UnavailablePolicy {
    /// The image / animation / layer bound to the metric is not drawn.
    #[default]
    Hide,
    /// Keep it but frozen: animations stop on the first frame, tints are dropped
    /// (original colors) and gauges are not drawn.
    Static,
}

/// Smooths over transient sampling failures: a metric that was readable keeps its last good
/// reading for up to [`HOLD_SAMPLES`] consecutive failed samples. A metric that never had a
/// good reading is unavailable immediately.
#[derive(Debug, Default)]
pub struct MetricHold {
    state: HashMap<String, HoldEntry>,
}

#[derive(Debug, Default)]
struct HoldEntry {
    last_good: Option<MetricReading>,
    misses: u32,
}

impl MetricHold {
    pub fn new() -> Self {
        Self::default()
    }

    /// Call exactly once per freshly collected sample (never for re-applied snapshots).
    pub fn apply(&mut self, snap: &mut TelemetrySnapshot) {
        for (key, reading) in snap.metrics.iter_mut() {
            let entry = self.state.entry(key.clone()).or_default();
            if reading.available {
                entry.last_good = Some(reading.clone());
                entry.misses = 0;
            } else if let Some(good) = entry.last_good.as_ref() {
                entry.misses += 1;
                if entry.misses <= HOLD_SAMPLES {
                    *reading = good.clone();
                } else {
                    entry.last_good = None;
                }
            }
        }
    }
}

/// Number of effects (tray channels / scene layer bindings) bound to each metric key under the
/// currently active configuration.
pub fn collect_bound_metrics(
    profile: &BindingProfile,
    scene: Option<(&SceneDef, Option<&ScenePackOverride>)>,
) -> BTreeMap<String, usize> {
    collect_bound_metrics_for_tray(profile, scene, None)
}

/// Like [`collect_bound_metrics`] for animation-based packs: `tray_layer_metrics` are the metrics
/// of the enabled tray layers (with overrides applied). When given, the tray body-speed binding is
/// not used (the layers are bound instead); mood tint and fill gauge still count when the pack has
/// tray layers, and nothing of the tray bindings counts when it has none.
pub fn collect_bound_metrics_for_tray(
    profile: &BindingProfile,
    scene: Option<(&SceneDef, Option<&ScenePackOverride>)>,
    tray_layer_metrics: Option<&[String]>,
) -> BTreeMap<String, usize> {
    let mut out: BTreeMap<String, usize> = BTreeMap::new();
    let mut add = |m: &str| {
        let m = m.trim();
        if !m.is_empty() && m != "none" && m != "__none__" {
            *out.entry(m.to_string()).or_default() += 1;
        }
    };

    // `None`: legacy accounting (body speed + mood + fill). `Some(layers)`: the tray body is made of
    // tray layers; with no layer the tray is just the app icon, so no tray binding is drawn.
    let tray_has_overlays = tray_layer_metrics.map_or(true, |m| !m.is_empty());
    if let Some(metrics) = tray_layer_metrics {
        for m in metrics {
            add(m);
        }
    }
    if tray_has_overlays && profile.tray_mode != TrayMode::Pinned {
        let tb = &profile.tray_bindings;
        if tray_layer_metrics.is_none() {
            add(&tb.body_anim.metric);
        }
        if tb.mood_tint.enabled && tb.fill_gauge.style != FillStyle::Body {
            add(&tb.mood_tint.metric);
        }
        if tb.fill_gauge.style != FillStyle::None {
            add(&tb.fill_gauge.metric);
        }
    }

    if let Some((def, overrides)) = scene {
        for layer in &def.layers {
            let ov = overrides.and_then(|o| o.layer_overrides.get(&layer.id));
            if !ov.and_then(|o| o.enabled).unwrap_or(layer.enabled) {
                continue;
            }
            let base_metric = if layer.kind == SceneLayerKind::Tint {
                layer.metric.as_deref().or(layer.tint_metric.as_deref())
            } else {
                layer.metric.as_deref()
            };
            let metric = ov
                .and_then(|o| o.metric.as_ref().map(|m| m.as_deref()))
                .unwrap_or(base_metric);
            if let Some(m) = metric {
                add(m);
            }
            if layer.kind == SceneLayerKind::Sprite {
                let palette = ov.and_then(|o| o.tint_palette).unwrap_or(layer.tint_palette);
                let tint = ov
                    .and_then(|o| o.tint_metric.as_ref().map(|m| m.as_deref()))
                    .unwrap_or(layer.tint_metric.as_deref());
                if let (Some(m), true) = (tint, palette != TintPalette::None) {
                    add(m);
                }
            }
            let opacity = ov
                .and_then(|o| o.opacity_metric.as_deref())
                .or(layer.opacity_metric.as_deref());
            if let Some(m) = opacity {
                add(m);
            }
        }
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnavailableMetric {
    pub metric: String,
    /// Number of bound effects affected.
    pub effects: usize,
    /// Human-readable cause from sensor diagnostics (may be empty).
    pub reason: String,
}

/// Bound metrics that the snapshot reports as unavailable. Without a snapshot nothing is
/// known yet, so nothing is reported.
pub fn unavailable_bound_metrics(
    snapshot: Option<&TelemetrySnapshot>,
    bound: &BTreeMap<String, usize>,
) -> Vec<UnavailableMetric> {
    let Some(snap) = snapshot else {
        return Vec::new();
    };
    bound
        .iter()
        .filter(|(k, _)| !snap.metrics.get(k.as_str()).is_some_and(|m| m.available))
        .map(|(k, n)| UnavailableMetric {
            metric: k.clone(),
            effects: *n,
            reason: snap
                .diagnostics
                .iter()
                .find(|d| d.sensor == *k && !d.available)
                .map(|d| d.detail.clone())
                .unwrap_or_default(),
        })
        .collect()
}

/// Draws a static yellow exclamation badge (about 1/4 of the icon) in the top-right corner.
pub fn apply_warning_badge(img: &RgbaImage) -> RgbaImage {
    let mut out = img.clone();
    let side = (img.width.min(img.height) / 4).max(6);
    let x0 = img.width.saturating_sub(side);
    let y0 = 0u32;
    let r = side as f32 / 2.0;
    let (cx, cy) = (x0 as f32 + r, y0 as f32 + r);
    let dark = [60u8, 40, 0, 255];
    let yellow = [255u8, 200, 0, 255];
    for y in y0..(y0 + side).min(img.height) {
        for x in x0..(x0 + side).min(img.width) {
            let d = (((x as f32 + 0.5) - cx).powi(2) + ((y as f32 + 0.5) - cy).powi(2)).sqrt();
            if d <= r {
                out.set_pixel(x, y, if d > r - 1.0 { dark } else { yellow });
            }
        }
    }
    // Exclamation mark: stem + dot, in the dark color.
    let mx = (cx.floor() as u32).min(img.width.saturating_sub(1));
    let stem_top = y0 + (side as f32 * 0.22).round() as u32;
    let stem_bot = y0 + (side as f32 * 0.62).round() as u32;
    let dot_y = y0 + (side as f32 * 0.76).round() as u32;
    let wide = side >= 12;
    for y in stem_top..=stem_bot.max(stem_top) {
        out.set_pixel(mx, y, dark);
        if wide {
            out.set_pixel(mx.saturating_sub(1), y, dark);
        }
    }
    out.set_pixel(mx, dot_y, dark);
    if wide {
        out.set_pixel(mx.saturating_sub(1), dot_y, dark);
        out.set_pixel(mx, dot_y + 1, dark);
        out.set_pixel(mx.saturating_sub(1), dot_y + 1, dark);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::preset_gaming_ai;
    use pulsesprite_telemetry::RawTelemetrySample;

    fn snap(fan: Option<u32>) -> TelemetrySnapshot {
        TelemetrySnapshot::from_raw(RawTelemetrySample {
            timestamp: 1,
            platform: "test".into(),
            cpu_usage: Some((10.0, "t".into())),
            fan_cpu_rpm: fan.map(|v| (v, "t".into())),
            ..Default::default()
        })
    }

    #[test]
    fn hold_keeps_last_good_for_three_samples_then_unavailable() {
        let mut hold = MetricHold::new();
        let mut s = snap(Some(2000));
        hold.apply(&mut s);
        assert!(s.metrics["fan.cpu"].available);
        for i in 1..=3 {
            let mut s = snap(None);
            hold.apply(&mut s);
            assert!(s.metrics["fan.cpu"].available, "held at miss {i}");
            assert_eq!(s.metrics["fan.cpu"].value, 2000.0);
        }
        let mut s = snap(None);
        hold.apply(&mut s);
        assert!(!s.metrics["fan.cpu"].available);
        // stays unavailable afterwards
        let mut s = snap(None);
        hold.apply(&mut s);
        assert!(!s.metrics["fan.cpu"].available);
    }

    #[test]
    fn hold_resets_after_recovery_and_never_available_is_immediate() {
        let mut hold = MetricHold::new();
        let mut s = snap(None);
        hold.apply(&mut s);
        assert!(!s.metrics["fan.cpu"].available);

        let mut s = snap(Some(1500));
        hold.apply(&mut s);
        let mut s = snap(None);
        hold.apply(&mut s);
        let mut s = snap(None);
        hold.apply(&mut s);
        let mut s = snap(Some(1600));
        hold.apply(&mut s);
        // counter reset: three more misses are tolerated again
        for _ in 0..3 {
            let mut s = snap(None);
            hold.apply(&mut s);
            assert!(s.metrics["fan.cpu"].available);
        }
        let mut s = snap(None);
        hold.apply(&mut s);
        assert!(!s.metrics["fan.cpu"].available);
    }

    #[test]
    fn bound_metrics_report_unavailable_with_effect_count() {
        let profile = preset_gaming_ai();
        let bound = collect_bound_metrics(&profile, None);
        assert_eq!(bound.get("fan.cpu"), Some(&1));
        let s = snap(None);
        let un = unavailable_bound_metrics(Some(&s), &bound);
        assert!(un.iter().any(|u| u.metric == "fan.cpu" && u.effects == 1));
        assert!(!un.iter().any(|u| u.metric == "cpu.usage"));
        assert!(unavailable_bound_metrics(None, &bound).is_empty());
    }

    #[test]
    fn badge_is_applied_in_corner_and_original_is_untouched() {
        let base = RgbaImage::new_transparent(32, 32);
        let badged = apply_warning_badge(&base);
        assert_ne!(base, badged);
        assert!(base.rgba.iter().all(|b| *b == 0));
        // top-right corner area has opaque yellow-ish pixels; bottom-left remains untouched
        assert_eq!(badged.get_pixel(0, 31), [0, 0, 0, 0]);
        let mut yellow = 0;
        for y in 0..8 {
            for x in 24..32 {
                let p = badged.get_pixel(x, y);
                if p[3] == 255 && p[0] == 255 && p[1] == 200 {
                    yellow += 1;
                }
            }
        }
        assert!(yellow > 10);
    }
}
