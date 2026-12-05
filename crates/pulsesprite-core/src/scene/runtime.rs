use super::model::*;
use super::tint::*;
use crate::availability::UnavailablePolicy;
use crate::bindings::resolve_metric;
use crate::compositor::RgbaImage;
use pulsesprite_telemetry::TelemetrySnapshot;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct SceneFrameResult {
    pub image: RgbaImage,
    /// Frame index shown by every sprite layer drawn in this render.
    pub layer_frame_indices: HashMap<String, usize>,
    pub is_alert: bool,
    pub is_hot: bool,
    pub active_composites: Vec<String>,
}

fn clean_target_layer_id(raw: Option<&str>) -> Option<&str> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty() && *s != "__all__")
}

/// Evaluate speed percentage stops (each `speed_pct` in 0..=100) into a 0.0..=1.0 ratio.
pub fn eval_speed_stops(stops: &[SpeedStopDef], val: f64) -> f32 {
    if stops.is_empty() {
        return 0.0;
    }
    let mut sorted: Vec<&SpeedStopDef> = stops.iter().collect();
    sorted.sort_by(|a, b| a.value.total_cmp(&b.value));
    if val <= sorted[0].value {
        return (sorted[0].speed_pct / 100.0).clamp(0.0, 1.0);
    }
    let last = sorted[sorted.len() - 1];
    if val >= last.value {
        return (last.speed_pct / 100.0).clamp(0.0, 1.0);
    }
    for pair in sorted.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if val >= a.value && val <= b.value {
            let span = (b.value - a.value).max(1e-6);
            let t = ((val - a.value) / span) as f32;
            let pct = a.speed_pct + (b.speed_pct - a.speed_pct) * t;
            return (pct / 100.0).clamp(0.0, 1.0);
        }
    }
    (last.speed_pct / 100.0).clamp(0.0, 1.0)
}

fn pick_custom_stage_index(
    ov: Option<&SceneLayerOverride>,
    max_len: usize,
    pct_opt: Option<f64>,
    fallback_lowest: bool,
) -> Option<usize> {
    let cstages = ov
        .and_then(|o| o.custom_stages.as_deref())
        .filter(|s| !s.is_empty())?;
    let valid: Vec<&SceneStageOverrideDef> =
        cstages.iter().filter(|cs| cs.stage_index < max_len).collect();
    if valid.is_empty() {
        return None;
    }
    let picked = if let Some(pct) = pct_opt {
        valid
            .iter()
            .copied()
            .filter(|cs| pct >= cs.min_value)
            .max_by(|a, b| a.min_value.total_cmp(&b.min_value))
            .or_else(|| {
                if fallback_lowest {
                    valid
                        .iter()
                        .copied()
                        .min_by(|a, b| a.min_value.total_cmp(&b.min_value))
                } else {
                    None
                }
            })
    } else if fallback_lowest {
        valid
            .iter()
            .copied()
            .min_by(|a, b| a.min_value.total_cmp(&b.min_value))
    } else {
        None
    };
    picked.map(|cs| cs.stage_index)
}

fn remap_linear_ratio(pct: f64, linear_range: Option<[f64; 2]>, fallback_ratio: f32) -> f32 {
    if let Some([lo_pct, hi_pct]) = linear_range {
        if (hi_pct - lo_pct).abs() > 1e-6 {
            ((pct - lo_pct) / (hi_pct - lo_pct)).clamp(0.0, 1.0) as f32
        } else if pct >= lo_pct {
            1.0
        } else {
            0.0
        }
    } else {
        fallback_ratio
    }
}

fn lerp_stage_index(max_len: usize, bounds: Option<[usize; 2]>, r_lin: f32) -> usize {
    if max_len <= 1 {
        return 0;
    }
    let last = max_len - 1;
    let [s0, s1] = bounds
        .map(|[a, b]| [a.min(last), b.min(last)])
        .unwrap_or([0, last]);
    let idx_f = (s0 as f32) + ((s1 as f32) - (s0 as f32)) * r_lin.clamp(0.0, 1.0);
    (idx_f.round() as isize).clamp(0, last as isize) as usize
}

fn normalized_range(val: f64, range: [f64; 2]) -> f32 {
    let lo = range[0];
    let hi = if range[1] > range[0] {
        range[1]
    } else {
        range[0] + 1.0
    };
    ((val - lo) / (hi - lo)).clamp(0.0, 1.0) as f32
}

fn clean_metric_key(raw: Option<&str>) -> Option<&str> {
    match raw {
        Some("") | Some("none") | Some("__none__") | None => None,
        Some(other) => Some(other),
    }
}

fn blit_scaled_over(
    dst: &mut RgbaImage,
    src: &RgbaImage,
    off_x: i32,
    off_y: i32,
    scale: f32,
    opacity: f32,
) {
    let s = scale.clamp(0.25, 8.0);
    let op = opacity.clamp(0.0, 1.0);
    if op <= 0.0 || src.width == 0 || src.height == 0 {
        return;
    }
    let dst_w = ((src.width as f32) * s).round().max(1.0) as i32;
    let dst_h = ((src.height as f32) * s).round().max(1.0) as i32;

    for dy in 0..dst_h {
        let py = off_y + dy;
        if py < 0 || py >= dst.height as i32 {
            continue;
        }
        let sy = ((dy as u32 * src.height) / dst_h as u32).min(src.height - 1);
        for dx in 0..dst_w {
            let px = off_x + dx;
            if px < 0 || px >= dst.width as i32 {
                continue;
            }
            let sx = ((dx as u32 * src.width) / dst_w as u32).min(src.width - 1);
            let spx = src.get_pixel(sx, sy);
            if spx[3] == 0 {
                continue;
            }
            let sa = (spx[3] as f32 / 255.0) * op;
            if sa <= 0.0 {
                continue;
            }
            let ux = px as u32;
            let uy = py as u32;
            if sa >= 1.0 {
                dst.set_pixel(ux, uy, [spx[0], spx[1], spx[2], 255]);
                continue;
            }
            let dpx = dst.get_pixel(ux, uy);
            let da = dpx[3] as f32 / 255.0;
            let out_a = sa + da * (1.0 - sa);
            if out_a <= 0.0 {
                continue;
            }
            let mut mixed = [0u8; 4];
            for c in 0..3 {
                let sc = spx[c] as f32 / 255.0;
                let dc = dpx[c] as f32 / 255.0;
                mixed[c] = (((sc * sa + dc * da * (1.0 - sa)) / out_a) * 255.0)
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
            mixed[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
            dst.set_pixel(ux, uy, mixed);
        }
    }
}

pub(crate) struct ResolvedLayerEval<'a> {
    eff_metric: Option<&'a str>,
    use_norm: bool,
    metric_reading: Option<(&'a str, &'a pulsesprite_telemetry::MetricReading)>,
    eff_val: Option<f64>,
    is_forced_shown: bool,
    /// A metric is bound but cannot be read; drawn according to the unavailable policy.
    metric_unavailable: bool,
}

fn eval_layer_visibility<'a>(
    layer: &'a SceneLayerDef,
    ov: Option<&'a SceneLayerOverride>,
    snapshot: Option<&'a TelemetrySnapshot>,
    forced_show: &HashSet<String>,
    forced_hide: &HashSet<String>,
    ignore_enabled: bool,
) -> Option<ResolvedLayerEval<'a>> {
    let enabled = ignore_enabled || ov.and_then(|o| o.enabled).unwrap_or(layer.enabled);
    if !enabled || forced_hide.contains(&layer.id) {
        return None;
    }

    let is_forced_shown = forced_show.contains(&layer.id);
    if layer.only_when_composite && !is_forced_shown {
        return None;
    }

    let fallback_layer_metric = if layer.kind == SceneLayerKind::Tint {
        layer.metric.as_deref().or(layer.tint_metric.as_deref())
    } else {
        layer.metric.as_deref()
    };
    let raw_eff_metric = ov
        .and_then(|o| o.metric.as_ref().map(|m| m.as_deref()))
        .unwrap_or(fallback_layer_metric);
    let eff_metric = clean_metric_key(raw_eff_metric);
    let is_metric_changed = eff_metric != clean_metric_key(fallback_layer_metric);
    let use_norm = ov
        .and_then(|o| o.use_normalized)
        .unwrap_or(is_metric_changed);

    let metric_reading = eff_metric.and_then(|key| {
        snapshot.and_then(|s| resolve_metric(s, key))
    });
    let eff_val = metric_reading.as_ref().map(|(_, reading)| {
        if use_norm {
            (reading.ratio * 100.0).clamp(0.0, 100.0)
        } else {
            reading.value
        }
    });

    if !is_forced_shown {
        let eff_gte = ov.and_then(|o| o.visible_gte).unwrap_or(layer.visible_gte);
        let eff_lte = ov.and_then(|o| o.visible_lte).unwrap_or(layer.visible_lte);
        if let Some(gte) = eff_gte {
            if !eff_val.is_some_and(|v| v >= gte) {
                return None;
            }
        }
        if let Some(lte) = eff_lte {
            if !eff_val.is_some_and(|v| v <= lte) {
                return None;
            }
        }
    }

    let metric_unavailable = eff_metric.is_some() && metric_reading.is_none();
    Some(ResolvedLayerEval {
        eff_metric,
        use_norm,
        metric_reading,
        eff_val,
        is_forced_shown,
        metric_unavailable,
    })
}

fn apply_tint_from_layer_config(
    img: &RgbaImage,
    layer: &SceneLayerDef,
    ov: Option<&SceneLayerOverride>,
    eval: &ResolvedLayerEval<'_>,
    snapshot: Option<&TelemetrySnapshot>,
    override_tint: Option<TintPalette>,
) -> (RgbaImage, bool) {
    let eff_palette = override_tint
        .or_else(|| ov.and_then(|o| o.tint_palette))
        .unwrap_or(layer.tint_palette);
    if eff_palette == TintPalette::None {
        return (img.clone(), false);
    }

    let (_eff_tint_metric, tint_reading, tint_use_norm, has_tint_binding) =
        if layer.kind == SceneLayerKind::Tint {
            let has_binding = eval.eff_metric.is_some();
            let reading = eval.metric_reading;
            let use_norm = ov.and_then(|o| o.tint_stops.as_ref()).is_some() || eval.use_norm;
            (eval.eff_metric, reading, use_norm, has_binding)
        } else {
            let raw_eff_tint_metric = ov
                .and_then(|o| o.tint_metric.as_ref().map(|m| m.as_deref()))
                .unwrap_or(layer.tint_metric.as_deref());
            let eff_tint_metric = clean_metric_key(raw_eff_tint_metric);
            let tint_use_norm = ov.and_then(|o| o.tint_stops.as_ref()).is_some()
                || (eff_tint_metric.is_none() && eval.use_norm);
            let reading = if let Some(tkey) = eff_tint_metric {
                snapshot.and_then(|s| s.metrics.get(tkey).filter(|m| m.available).map(|m| (tkey, m)))
            } else if eval.eff_metric.is_some() {
                eval.metric_reading
            } else {
                None
            };
            let has_binding = eff_tint_metric.is_some() || eval.eff_metric.is_some();
            (eff_tint_metric, reading, tint_use_norm, has_binding)
        };

    let eff_stops = ov
        .and_then(|o| o.tint_stops.as_deref())
        .unwrap_or(&layer.tint_stops);

    let resolved_tint_val = if override_tint.is_some() {
        None
    } else {
        tint_reading.map(|(_, m)| {
            if tint_use_norm {
                (m.ratio * 100.0).clamp(0.0, 100.0)
            } else {
                m.value
            }
        })
    };

    if eff_palette == TintPalette::Custom && override_tint.is_none() {
        let eff_tint_mode = ov.and_then(|o| o.tint_mode).unwrap_or(TintCurveMode::Linear);
        let out = if eff_stops.is_empty() {
            img.clone()
        } else if let Some(val) = resolved_tint_val {
            apply_custom_tint_stops_with_mode(img, eff_stops, val, eff_tint_mode)
        } else if !has_tint_binding {
            let fallback_val = eff_stops
                .iter()
                .map(|s| s.value)
                .fold(f64::NEG_INFINITY, f64::max);
            apply_custom_tint_stops_with_mode(img, eff_stops, fallback_val, eff_tint_mode)
        } else {
            img.clone()
        };
        return (out, false);
    }

    let tint_ratio = if override_tint.is_some() {
        1.0
    } else if let Some((_, m)) = tint_reading {
        if tint_use_norm {
            (m.ratio as f32).clamp(0.0, 1.0)
        } else if let Some(val) = resolved_tint_val {
            normalized_range(val, layer.tint_range)
        } else {
            0.0
        }
    } else if !has_tint_binding {
        0.8
    } else {
        0.0
    };
    let hot = matches!(eff_palette, TintPalette::Thermal | TintPalette::AlertRed)
        && tint_ratio >= 0.72;
    (apply_palette_tint(img, eff_palette, tint_ratio), hot)
}

/// Identity of an animation clock. Two layers (desktop sprite or tray) that reference the same
/// animation, are driven by the same metric and use the same playback tuning share one clock and
/// therefore always show the same frame; anything else runs independently.
fn clock_key(layer: &SceneLayerDef, ov: Option<&SceneLayerOverride>, eval: &ResolvedLayerEval<'_>) -> String {
    let anim = layer.animation.as_deref().unwrap_or(layer.id.as_str());
    let tuning = ov.map(|o| {
        format!(
            "{:?}|{:?}|{:?}|{:?}|{:?}",
            o.fps_range, o.speed_range, o.speed_stops, o.linear_pct_range, o.use_normalized
        )
    });
    format!("{anim}|{}|{}", eval.eff_metric.unwrap_or(""), tuning.unwrap_or_default())
}

#[derive(Default)]
pub struct SceneRuntime {
    layer_elapsed_ms: HashMap<String, f64>,
    policy: UnavailablePolicy,
    /// Total time fed through [`SceneRuntime::advance_clock`].
    clock_ms: f64,
    /// Value of `clock_ms` each layer has already consumed.
    layer_clock_seen: HashMap<String, f64>,
}

impl SceneRuntime {
    pub fn set_policy(&mut self, policy: UnavailablePolicy) {
        self.policy = policy;
    }

    pub fn policy(&self) -> UnavailablePolicy {
        self.policy
    }

    pub fn reset(&mut self) {
        self.layer_elapsed_ms.clear();
        self.layer_clock_seen.clear();
        self.clock_ms = 0.0;
    }

    /// Advances the shared scene clock. Every layer consumes each interval exactly once, no matter
    /// how many callers (desktop sprite, tray) evaluate it afterwards, so they always agree on
    /// the frame.
    pub fn advance_clock(&mut self, dt_ms: f64) {
        if dt_ms > 0.0 {
            self.clock_ms += dt_ms;
        }
    }

    /// Time the layer has not consumed yet (clamped so a long gap does not fast-forward it).
    fn consume_dt(&mut self, layer_id: &str) -> f64 {
        let seen = self.layer_clock_seen.entry(layer_id.to_string()).or_insert(0.0);
        let dt = (self.clock_ms - *seen).clamp(0.0, 500.0);
        *seen = self.clock_ms;
        dt
    }

    /// Frame of every tray layer (in `tray.layers` order): `Some(i)` draw frame i, `None` not
    /// drawn (disabled, hidden by its visibility condition, or unavailable metric under the Hide
    /// policy). Uses the same playback logic, overrides and clocks as desktop layers, so tray and
    /// desktop layers sharing an animation and metric show the same frame. Until the first
    /// telemetry snapshot arrives every enabled layer shows frame 0.
    pub fn tray_layer_frames(
        &mut self,
        tray: &crate::tray_scene::LoadedTray,
        overrides: Option<&ScenePackOverride>,
        snapshot: Option<&TelemetrySnapshot>,
    ) -> Vec<Option<usize>> {
        let none = HashSet::new();
        tray.layers
            .iter()
            .map(|layer| {
                let ov = overrides.and_then(|o| o.layer_overrides.get(&layer.id));
                let frames = tray.frames.get(&layer.id)?;
                if frames.is_empty() {
                    return None;
                }
                if snapshot.is_none() {
                    return if ov.and_then(|o| o.enabled).unwrap_or(layer.enabled) {
                        Some(0)
                    } else {
                        None
                    };
                }
                let eval = eval_layer_visibility(layer, ov, snapshot, &none, &none, false)?;
                self.layer_frame_index(layer, frames, ov, &eval)
                    .map(|i| i % frames.len())
            })
            .collect()
    }

    /// Frame index the layer shows right now, advancing the layer's own clock by the time that
    /// has passed since it was last evaluated. `None` means the layer is not drawn (unavailable
    /// metric under the Hide policy, no matching stage, ...).
    fn layer_frame_index(
        &mut self,
        layer: &SceneLayerDef,
        frames: &[(RgbaImage, u32)],
        ov: Option<&SceneLayerOverride>,
        eval: &ResolvedLayerEval<'_>,
    ) -> Option<usize> {
        let clock_key = clock_key(layer, ov, eval);
        let dt_ms = self.consume_dt(&clock_key);
        let eff_metric = eval.eff_metric;
        let use_norm = eval.use_norm;
        let metric_reading = eval.metric_reading;
        let eff_val = eval.eff_val;

        let ratio = metric_reading
            .as_ref()
            .map(|(_, reading)| {
                if use_norm {
                    (reading.ratio as f32).clamp(0.0, 1.0)
                } else {
                    normalized_range(reading.value, layer.level_range)
                }
            })
            .unwrap_or(0.0);

        let lin_ratio = remap_linear_ratio(
            (ratio as f64) * 100.0,
            ov.and_then(|o| o.linear_pct_range),
            ratio,
        );

        let frame_idx = if eval.metric_unavailable {
            match (self.policy, layer.playback) {
                // Hidden, or a gauge whose height would look like a reading: not drawn.
                (UnavailablePolicy::Hide, _)
                | (UnavailablePolicy::Static, LayerPlaybackMode::LevelFrame) => return None,
                // Frame animations stop on their first frame.
                (UnavailablePolicy::Static, _) => 0,
            }
        } else {
        match layer.playback {
            LayerPlaybackMode::LevelFrame => {
                if frames.len() == 1 {
                    0
                } else if let Some(idx) = pick_custom_stage_index(
                    ov,
                    frames.len(),
                    metric_reading
                        .as_ref()
                        .map(|(_, r)| (r.ratio * 100.0).clamp(0.0, 100.0)),
                    true,
                ) {
                    idx
                } else {
                    lerp_stage_index(
                        frames.len(),
                        ov.and_then(|o| o.linear_stage_range),
                        lin_ratio,
                    )
                }
            }
            LayerPlaybackMode::StageAnim => {
                let custom_match: Option<&LayerStageDef> = pick_custom_stage_index(
                    ov,
                    layer.stages.len(),
                    metric_reading
                        .as_ref()
                        .map(|(_, r)| (r.ratio * 100.0).clamp(0.0, 100.0)),
                    eff_metric.is_none() || eval.is_forced_shown,
                )
                .map(|idx| &layer.stages[idx]);

                let has_custom_stages = ov
                    .and_then(|o| o.custom_stages.as_deref())
                    .is_some_and(|s| !s.is_empty());
                let lin_stage_range = ov.and_then(|o| o.linear_pct_range);
                let lin_stage_bounds = ov.and_then(|o| o.linear_stage_range);

                let chosen_stage: Option<&LayerStageDef> = if has_custom_stages {
                    custom_match
                } else if (lin_stage_range.is_some() || lin_stage_bounds.is_some())
                    && !layer.stages.is_empty()
                {
                    if let Some((_, r)) = metric_reading.as_ref() {
                        let pct = (r.ratio * 100.0).clamp(0.0, 100.0);
                        let r_lin = remap_linear_ratio(
                            pct,
                            lin_stage_range,
                            (r.ratio as f32).clamp(0.0, 1.0),
                        );
                        let idx =
                            lerp_stage_index(layer.stages.len(), lin_stage_bounds, r_lin);
                        Some(&layer.stages[idx])
                    } else if eff_metric.is_none() || eval.is_forced_shown {
                        let idx =
                            lerp_stage_index(layer.stages.len(), lin_stage_bounds, 0.0);
                        Some(&layer.stages[idx])
                    } else {
                        None
                    }
                } else if !layer.stages.is_empty() {
                    let custom_mins = ov.and_then(|o| o.stage_min_values.as_deref());
                    let eff_stage_min = |idx: usize, st: &LayerStageDef| -> f64 {
                        if let Some(v) = custom_mins.and_then(|arr| arr.get(idx).copied()) {
                            v
                        } else if use_norm && layer.level_range[1] > layer.level_range[0] {
                            (normalized_range(st.min_value, layer.level_range) * 100.0) as f64
                        } else {
                            st.min_value
                        }
                    };
                    let matched = eff_val.and_then(|val| {
                        layer
                            .stages
                            .iter()
                            .enumerate()
                            .filter(|(idx, st)| val >= eff_stage_min(*idx, st))
                            .max_by(|(ia, a), (ib, b)| {
                                eff_stage_min(*ia, a).total_cmp(&eff_stage_min(*ib, b))
                            })
                            .map(|(_, st)| st)
                    });
                    match matched {
                        Some(st) => Some(st),
                        None if eval.is_forced_shown || eff_metric.is_none() => layer
                            .stages
                            .iter()
                            .enumerate()
                            .min_by(|(ia, a), (ib, b)| {
                                eff_stage_min(*ia, a).total_cmp(&eff_stage_min(*ib, b))
                            })
                            .map(|(_, st)| st),
                        None => None,
                    }
                } else {
                    None
                };
                if !layer.stages.is_empty() && chosen_stage.is_none() {
                    return None;
                }
                if let Some(st) = chosen_stage {
                    if st.frame_count == 0 || st.frame_start >= frames.len() {
                        return None;
                    }
                }
                let (start, end, stage_fps) = match chosen_stage {
                    Some(st) => {
                        let s = st.frame_start.min(frames.len().saturating_sub(1));
                        let e = (s + st.frame_count).min(frames.len());
                        (s, e, st.fps.filter(|v| *v > 0.0))
                    }
                    None => (0, frames.len(), None),
                };
                let slice = &frames[start..end];
                if slice.is_empty() {
                    return None;
                }
                let chosen = if let Some(fps) = stage_fps {
                    let frame_ms = 1000.0 / (fps.clamp(0.5, 20.0) as f64);
                    let total_cycle = frame_ms * (slice.len() as f64);
                    let entry = self.layer_elapsed_ms.entry(clock_key.clone()).or_insert(0.0);
                    *entry = (*entry + (dt_ms as f64)) % total_cycle.max(1.0);
                    ((*entry / frame_ms) as usize).min(slice.len() - 1)
                } else {
                    let total_cycle: u32 = slice.iter().map(|(_, ms)| (*ms).max(80)).sum();
                    let entry = self.layer_elapsed_ms.entry(clock_key.clone()).or_insert(0.0);
                    *entry = (*entry + (dt_ms as f64)) % (total_cycle.max(1) as f64);
                    let mut rem = *entry;
                    let mut idx_found = 0usize;
                    for (idx, (_, ms)) in slice.iter().enumerate() {
                        let d = (*ms).max(80) as f64;
                        if rem < d {
                            idx_found = idx;
                            break;
                        }
                        rem -= d;
                    }
                    idx_found
                };
                start + chosen
            }
            LayerPlaybackMode::Loop | LayerPlaybackMode::Speed => {
                let speed_ratio = if layer.playback == LayerPlaybackMode::Speed {
                    if let Some(stops) = ov
                        .and_then(|o| o.speed_stops.as_deref())
                        .filter(|s| !s.is_empty())
                    {
                        eval_speed_stops(stops, (ratio as f64) * 100.0)
                    } else {
                        lin_ratio
                    }
                } else {
                    lin_ratio
                };
                let target_fps_opt = if layer.playback == LayerPlaybackMode::Speed {
                    ov.and_then(|o| o.fps_range)
                        .or(layer.fps_range)
                        .map(|fps_pair| {
                            let lo = fps_pair[0].clamp(0.5, 10.0);
                            let hi = fps_pair[1].clamp(lo, 10.0);
                            (lo + (hi - lo) * speed_ratio).clamp(0.5, 10.0)
                        })
                } else {
                    None
                };

                if let Some(target_fps) = target_fps_opt {
                    let frame_ms = 1000.0 / (target_fps as f64);
                    let total_cycle = frame_ms * (frames.len() as f64);
                    let entry =
                        self.layer_elapsed_ms.entry(clock_key.clone()).or_insert(0.0);
                    *entry = (*entry + (dt_ms as f64)) % total_cycle.max(1.0);
                    ((*entry / frame_ms) as usize).min(frames.len() - 1)
                } else {
                    let mult = if layer.playback == LayerPlaybackMode::Speed {
                        let spd = ov.and_then(|o| o.speed_range).unwrap_or(layer.speed_range);
                        let lo = spd[0].max(0.2);
                        let hi = spd[1].max(lo);
                        (lo + (hi - lo) * speed_ratio) as f64
                    } else {
                        1.0
                    };
                    let total_cycle: u32 = frames.iter().map(|(_, ms)| (*ms).max(80)).sum();
                    let entry = self.layer_elapsed_ms.entry(clock_key.clone()).or_insert(0.0);
                    *entry = (*entry + (dt_ms as f64) * mult) % (total_cycle.max(1) as f64);
                    let mut rem = *entry;
                    let mut chosen = 0usize;
                    for (idx, (_, ms)) in frames.iter().enumerate() {
                        let d = (*ms).max(80) as f64;
                        if rem < d {
                            chosen = idx;
                            break;
                        }
                        rem -= d;
                    }
                    chosen
                }
            }
        }
        };
        Some(frame_idx)
    }

    pub fn render_scene(
        &mut self,
        loaded: &LoadedScene,
        overrides: Option<&ScenePackOverride>,
        snapshot: Option<&TelemetrySnapshot>,
        dt_ms: u64,
    ) -> SceneFrameResult {
        self.advance_clock(dt_ms as f64);
        let mut frame_indices: HashMap<String, usize> = HashMap::new();
        let mut forced_show: HashSet<String> = HashSet::new();
        let mut forced_hide: HashSet<String> = HashSet::new();
        let mut override_tint: Option<TintPalette> = None;
        let mut active_composites: Vec<String> = Vec::new();
        let mut composite_alert = false;

        if let Some(snap) = snapshot {
            for rule in &loaded.def.composite_rules {
                let rule_enabled = overrides
                    .and_then(|o| o.composite_enabled.get(&rule.id).copied())
                    .unwrap_or(rule.enabled);
                if !rule_enabled || rule.conditions.is_empty() {
                    continue;
                }

                let mut matched_all = true;
                let mut matched_any = false;
                for cond in &rule.conditions {
                    let hit = snap
                        .metrics
                        .get(&cond.metric)
                        .filter(|m| m.available)
                        .is_some_and(|m| match cond.op {
                            ConditionOp::Gte => m.value >= cond.value,
                            ConditionOp::Lte => m.value <= cond.value,
                        });
                    if hit {
                        matched_any = true;
                    } else {
                        matched_all = false;
                    }
                }
                let triggered = match rule.match_mode {
                    CompositeMatchMode::All => matched_all,
                    CompositeMatchMode::Any => matched_any,
                };
                if triggered {
                    active_composites.push(rule.name.clone());
                    for lid in &rule.show_layers {
                        forced_show.insert(lid.clone());
                    }
                    for lid in &rule.hide_layers {
                        forced_hide.insert(lid.clone());
                    }
                    if let Some(pal) = rule.override_tint {
                        override_tint = Some(pal);
                    }
                    if rule.trigger_alert_halo {
                        composite_alert = true;
                    }
                }
            }
        }

        let mut sorted_layers: Vec<&SceneLayerDef> = loaded.def.layers.iter().collect();
        sorted_layers.sort_by_key(|l| l.z_index);

        let mut targeted_tints: HashMap<&str, Vec<(&SceneLayerDef, Option<&SceneLayerOverride>, ResolvedLayerEval<'_>)>> =
            HashMap::new();
        for layer in &sorted_layers {
            if layer.kind != SceneLayerKind::Tint {
                continue;
            }
            if let Some(target_id) = clean_target_layer_id(layer.target_layer_id.as_deref()) {
                let ov = overrides.and_then(|o| o.layer_overrides.get(&layer.id));
                if let Some(eval) = eval_layer_visibility(layer, ov, snapshot, &forced_show, &forced_hide, false) {
                    targeted_tints.entry(target_id).or_default().push((layer, ov, eval));
                }
            }
        }

        let mut canvas = RgbaImage::new_transparent(loaded.def.width, loaded.def.height);
        let mut is_hot = false;

        for layer in sorted_layers {
            let ov = overrides.and_then(|o| o.layer_overrides.get(&layer.id));
            let Some(eval) = eval_layer_visibility(layer, ov, snapshot, &forced_show, &forced_hide, false) else {
                continue;
            };

            if layer.kind == SceneLayerKind::Tint {
                if clean_target_layer_id(layer.target_layer_id.as_deref()).is_none() {
                    let (next_canvas, hot) =
                        apply_tint_from_layer_config(&canvas, layer, ov, &eval, snapshot, override_tint);
                    canvas = next_canvas;
                    is_hot |= hot;
                }
                continue;
            }

            let Some(frames) = loaded.layer_frames.get(&layer.id) else {
                continue;
            };
            if frames.is_empty() {
                continue;
            }

            let Some(frame_idx) = self.layer_frame_index(layer, frames, ov, &eval) else {
                continue;
            };
            frame_indices.insert(layer.id.clone(), frame_idx % frames.len());

            let (ref raw_frame, _) = frames[frame_idx % frames.len()];

            let has_targeted_tints = targeted_tints.contains_key(layer.id.as_str());
            let (mut tinted_frame, embedded_hot) = apply_tint_from_layer_config(
                raw_frame,
                layer,
                ov,
                &eval,
                snapshot,
                if has_targeted_tints { None } else { override_tint },
            );
            is_hot |= embedded_hot;

            if let Some(tint_list) = targeted_tints.get(layer.id.as_str()) {
                for (tint_layer, tint_ov, tint_eval) in tint_list {
                    let (next_frame, hot) = apply_tint_from_layer_config(
                        &tinted_frame,
                        tint_layer,
                        *tint_ov,
                        tint_eval,
                        snapshot,
                        override_tint,
                    );
                    tinted_frame = next_frame;
                    is_hot |= hot;
                }
            }

            let eff_op_metric = ov
                .and_then(|o| o.opacity_metric.as_deref())
                .map(|raw| clean_metric_key(Some(raw)))
                .unwrap_or_else(|| clean_metric_key(layer.opacity_metric.as_deref()));

            let eff_opacity = if let Some(okey) = eff_op_metric {
                if let Some(m) = snapshot.and_then(|s| s.metrics.get(okey).filter(|m| m.available))
                {
                    let base_op_ratio = if ov.and_then(|o| o.opacity_metric.as_ref()).is_some()
                        || ov.and_then(|o| o.use_normalized).unwrap_or(false)
                    {
                        (m.ratio as f32).clamp(0.0, 1.0)
                    } else {
                        normalized_range(m.value, layer.opacity_metric_range)
                    };
                    let op_ratio = if layer.metric.is_none() {
                        remap_linear_ratio(
                            (base_op_ratio as f64) * 100.0,
                            ov.and_then(|o| o.linear_pct_range),
                            base_op_ratio,
                        )
                    } else {
                        base_op_ratio
                    };
                    let out = ov
                        .and_then(|o| o.opacity_output_range)
                        .unwrap_or(layer.opacity_output_range);
                    let factor = (out[0] + (out[1] - out[0]) * op_ratio).clamp(0.0, 1.0);
                    factor * layer.opacity
                } else {
                    layer.opacity
                }
            } else {
                layer.opacity
            };

            blit_scaled_over(
                &mut canvas,
                &tinted_frame,
                layer.x,
                layer.y,
                layer.scale,
                eff_opacity,
            );
        }

        SceneFrameResult {
            layer_frame_indices: frame_indices,
            image: canvas,
            is_alert: composite_alert,
            is_hot,
            active_composites,
        }
    }
}

