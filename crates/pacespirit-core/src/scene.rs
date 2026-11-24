use crate::bindings::resolve_metric;
use crate::compositor::RgbaImage;
use crate::manifest::{validate_safe_filename, FrameDef};
use pacespirit_telemetry::TelemetrySnapshot;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

fn default_true() -> bool {
    true
}

fn default_scale() -> f32 {
    1.0
}

fn default_opacity() -> f32 {
    1.0
}

fn default_speed_range() -> [f32; 2] {
    [0.6, 3.0]
}

fn default_level_range() -> [f64; 2] {
    [0.0, 100.0]
}

fn default_tint_range() -> [f64; 2] {
    [45.0, 85.0]
}

fn default_tint_strength() -> f32 {
    0.48
}

fn default_opacity_output_range() -> [f32; 2] {
    [0.2, 1.0]
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum LayerPlaybackMode {
    #[default]
    Loop,
    Speed,
    LevelFrame,
    StageAnim,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LayerStageDef {
    pub name: String,
    #[serde(default)]
    pub min_value: f64,
    #[serde(default)]
    pub frame_start: usize,
    #[serde(default)]
    pub frame_count: usize,
    #[serde(default)]
    pub fps: Option<f32>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TintPalette {
    #[default]
    None,
    Thermal,
    CoolBlue,
    NeonPurple,
    AlertRed,
    EcoGreen,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TintStopDef {
    pub value: f64,
    pub color: String,
    #[serde(default = "default_tint_strength")]
    pub strength: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ConditionOp {
    #[default]
    Gte,
    Lte,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CompositeMatchMode {
    #[default]
    All,
    Any,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SceneLayerDef {
    pub id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default = "default_scale")]
    pub scale: f32,
    #[serde(default)]
    pub z_index: i32,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    pub frames: Vec<FrameDef>,
    #[serde(default)]
    pub metric: Option<String>,
    #[serde(default)]
    pub fallback: Option<String>,
    #[serde(default)]
    pub playback: LayerPlaybackMode,
    #[serde(default = "default_speed_range")]
    pub speed_range: [f32; 2],
    #[serde(default = "default_level_range")]
    pub level_range: [f64; 2],
    #[serde(default)]
    pub visible_gte: Option<f64>,
    #[serde(default)]
    pub visible_lte: Option<f64>,
    #[serde(default)]
    pub only_when_composite: bool,
    #[serde(default)]
    pub tint_metric: Option<String>,
    #[serde(default)]
    pub tint_palette: TintPalette,
    #[serde(default = "default_tint_range")]
    pub tint_range: [f64; 2],
    #[serde(default)]
    pub tint_stops: Vec<TintStopDef>,
    #[serde(default)]
    pub stages: Vec<LayerStageDef>,
    #[serde(default)]
    pub opacity_metric: Option<String>,
    #[serde(default = "default_level_range")]
    pub opacity_metric_range: [f64; 2],
    #[serde(default = "default_opacity_output_range")]
    pub opacity_output_range: [f32; 2],
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CompositeCondition {
    pub metric: String,
    #[serde(default)]
    pub op: ConditionOp,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CompositeRuleDef {
    pub id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub match_mode: CompositeMatchMode,
    #[serde(default)]
    pub conditions: Vec<CompositeCondition>,
    #[serde(default)]
    pub show_layers: Vec<String>,
    #[serde(default)]
    pub hide_layers: Vec<String>,
    #[serde(default)]
    pub override_tint: Option<TintPalette>,
    #[serde(default)]
    pub trigger_alert_halo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SceneDef {
    pub width: u32,
    pub height: u32,
    pub layers: Vec<SceneLayerDef>,
    #[serde(default)]
    pub composite_rules: Vec<CompositeRuleDef>,
}

/// Lightweight per-layer runtime binding overrides exposed in the client Settings window.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct SceneLayerOverride {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub metric: Option<Option<String>>,
    #[serde(default)]
    pub visible_gte: Option<Option<f64>>,
    #[serde(default)]
    pub visible_lte: Option<Option<f64>>,
    #[serde(default)]
    pub tint_metric: Option<Option<String>>,
    #[serde(default)]
    pub tint_palette: Option<TintPalette>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct ScenePackOverride {
    #[serde(default)]
    pub layer_overrides: HashMap<String, SceneLayerOverride>,
    #[serde(default)]
    pub composite_enabled: HashMap<String, bool>,
}

pub struct LoadedScene {
    pub def: SceneDef,
    pub layer_frames: HashMap<String, Vec<(RgbaImage, u32)>>,
}

#[derive(Debug, Clone)]
pub struct SceneFrameResult {
    pub image: RgbaImage,
    pub is_alert: bool,
    pub is_hot: bool,
    pub active_composites: Vec<String>,
}

pub fn validate_scene_def(scene: &SceneDef) -> Result<(), String> {
    if scene.width < 32 || scene.width > 256 || scene.height < 32 || scene.height > 256 {
        return Err(format!(
            "scene dimensions {}x{} out of supported range 32..=256",
            scene.width, scene.height
        ));
    }
    if scene.layers.is_empty() {
        return Err("scene.layers must not be empty".to_string());
    }
    let mut ids = HashSet::new();
    for layer in &scene.layers {
        let lid = layer.id.trim();
        if lid.is_empty()
            || lid.contains("..")
            || lid.contains('/')
            || lid.contains('\\')
            || lid.contains(':')
        {
            return Err(format!("unsafe scene layer id '{}'", layer.id));
        }
        if !ids.insert(lid.to_string()) {
            return Err(format!("duplicate scene layer id '{}'", layer.id));
        }
        if layer.frames.is_empty() {
            return Err(format!("scene layer '{}' has no frames", layer.id));
        }
        for f in &layer.frames {
            validate_safe_filename(f.file())?;
        }
        for st in &layer.tint_stops {
            if parse_hex_rgb(&st.color).is_none() {
                return Err(format!(
                    "scene layer '{}' has invalid tint_stop color '{}' (expected #RRGGBB)",
                    layer.id, st.color
                ));
            }
        }
        for st in &layer.stages {
            if st.frame_count > 0 && st.frame_start.saturating_add(st.frame_count) > layer.frames.len() {
                return Err(format!(
                    "scene layer '{}' stage '{}' frame range {}..{} exceeds {} frames",
                    layer.id,
                    st.name,
                    st.frame_start,
                    st.frame_start.saturating_add(st.frame_count),
                    layer.frames.len()
                ));
            }
        }
    }
    Ok(())
}

pub fn parse_hex_rgb(hex: &str) -> Option<[f32; 3]> {
    let trimmed = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if trimmed.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&trimmed[0..2], 16).ok()? as f32;
    let g = u8::from_str_radix(&trimmed[2..4], 16).ok()? as f32;
    let b = u8::from_str_radix(&trimmed[4..6], 16).ok()? as f32;
    Some([r, g, b])
}

fn blend_tint_rgb(img: &RgbaImage, target_rgb: [f32; 3], strength: f32) -> RgbaImage {
    let s = strength.clamp(0.0, 1.0);
    if s <= 0.01 {
        return img.clone();
    }
    let mut out = img.rgba.clone();
    for px in out.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        if px[0] < 64 && px[1] < 64 && px[2] < 64 {
            continue;
        }
        for c in 0..3 {
            let mixed = px[c] as f32 * (1.0 - s) + target_rgb[c] * s;
            px[c] = mixed.round().clamp(0.0, 255.0) as u8;
        }
    }
    RgbaImage {
        width: img.width,
        height: img.height,
        rgba: out,
    }
}

/// Applies smooth multi-stop custom color gradient tinting for a metric value while
/// strictly preserving dark outlines (`r < 64 && g < 64 && b < 64`).
pub fn apply_custom_tint_stops(img: &RgbaImage, stops: &[TintStopDef], val: f64) -> RgbaImage {
    let mut valid: Vec<(f64, [f32; 3], f32)> = stops
        .iter()
        .filter_map(|s| parse_hex_rgb(&s.color).map(|rgb| (s.value, rgb, s.strength.clamp(0.0, 1.0))))
        .collect();
    if valid.is_empty() {
        return img.clone();
    }
    valid.sort_by(|a, b| a.0.total_cmp(&b.0));

    let (target_rgb, strength) = if val <= valid[0].0 {
        (valid[0].1, valid[0].2)
    } else if val >= valid[valid.len() - 1].0 {
        let last = valid[valid.len() - 1];
        (last.1, last.2)
    } else {
        let mut chosen = (valid[0].1, valid[0].2);
        for pair in valid.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if val <= b.0 {
                let span = (b.0 - a.0).max(1e-9);
                let t = ((val - a.0) / span).clamp(0.0, 1.0) as f32;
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

    blend_tint_rgb(img, target_rgb, strength)
}

/// Applies smooth procedural palette tinting to non-dark interior pixels while strictly
/// preserving dark outlines (`r < 64 && g < 64 && b < 64`).
pub fn apply_palette_tint(img: &RgbaImage, palette: TintPalette, ratio: f32) -> RgbaImage {
    let r = ratio.clamp(0.0, 1.0);
    if palette == TintPalette::None || palette == TintPalette::Custom || r <= 0.01 {
        return img.clone();
    }

    let (target_rgb, max_strength): ([f32; 3], f32) = match palette {
        TintPalette::None | TintPalette::Custom => return img.clone(),
        TintPalette::Thermal => {
            if r < 0.5 {
                let t = r * 2.0;
                ([255.0, 175.0 - 45.0 * t, 64.0 - 20.0 * t], 0.36 * t)
            } else {
                let t = (r - 0.5) * 2.0;
                ([255.0, 130.0 - 74.0 * t, 44.0], 0.24 + 0.34 * t)
            }
        }
        TintPalette::CoolBlue => ([72.0, 184.0, 255.0], 0.45 * r),
        TintPalette::NeonPurple => ([202.0, 96.0, 255.0], 0.46 * r),
        TintPalette::AlertRed => ([255.0, 58.0, 54.0], 0.52 * r),
        TintPalette::EcoGreen => {
            if r < 0.65 {
                ([56.0, 218.0, 138.0], 0.34)
            } else {
                let t = (r - 0.65) / 0.35;
                ([56.0 + 194.0 * t, 218.0 - 140.0 * t, 138.0 - 90.0 * t], 0.38 + 0.16 * t)
            }
        }
    };

    blend_tint_rgb(img, target_rgb, max_strength)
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

#[derive(Default)]
pub struct SceneRuntime {
    layer_elapsed_ms: HashMap<String, f64>,
}

impl SceneRuntime {
    pub fn reset(&mut self) {
        self.layer_elapsed_ms.clear();
    }

    pub fn render_scene(
        &mut self,
        loaded: &LoadedScene,
        overrides: Option<&ScenePackOverride>,
        snapshot: Option<&TelemetrySnapshot>,
        dt_ms: u64,
    ) -> SceneFrameResult {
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

        let mut canvas = RgbaImage::new_transparent(loaded.def.width, loaded.def.height);
        let mut is_hot = false;

        for layer in sorted_layers {
            let ov = overrides.and_then(|o| o.layer_overrides.get(&layer.id));
            let enabled = ov.and_then(|o| o.enabled).unwrap_or(layer.enabled);
            if !enabled || forced_hide.contains(&layer.id) {
                continue;
            }

            let is_forced_shown = forced_show.contains(&layer.id);
            if layer.only_when_composite && !is_forced_shown {
                continue;
            }

            let eff_metric = ov
                .and_then(|o| o.metric.as_ref().map(|m| m.as_deref()))
                .unwrap_or(layer.metric.as_deref());
            let metric_reading = eff_metric.and_then(|key| {
                snapshot.and_then(|s| resolve_metric(s, key, layer.fallback.as_deref()))
            });

            if !is_forced_shown {
                let eff_gte = ov.and_then(|o| o.visible_gte).unwrap_or(layer.visible_gte);
                let eff_lte = ov.and_then(|o| o.visible_lte).unwrap_or(layer.visible_lte);
                if let Some(gte) = eff_gte {
                    if !metric_reading.as_ref().is_some_and(|r| r.1.value >= gte) {
                        continue;
                    }
                }
                if let Some(lte) = eff_lte {
                    if !metric_reading.as_ref().is_some_and(|r| r.1.value <= lte) {
                        continue;
                    }
                }
            }

            let Some(frames) = loaded.layer_frames.get(&layer.id) else {
                continue;
            };
            if frames.is_empty() {
                continue;
            }

            let ratio = metric_reading
                .as_ref()
                .map(|(resolved_key, reading)| {
                    if eff_metric.is_some_and(|primary| *resolved_key != primary) {
                        (reading.ratio as f32).clamp(0.0, 1.0)
                    } else {
                        normalized_range(reading.value, layer.level_range)
                    }
                })
                .unwrap_or(0.0);

            let frame_idx = match layer.playback {
                LayerPlaybackMode::LevelFrame => {
                    if frames.len() == 1 {
                        0
                    } else {
                        ((ratio * (frames.len() - 1) as f32).round() as usize)
                            .min(frames.len() - 1)
                    }
                }
                LayerPlaybackMode::StageAnim => {
                    let chosen_stage = if !layer.stages.is_empty() {
                        let matched = metric_reading.as_ref().and_then(|r| {
                            layer
                                .stages
                                .iter()
                                .filter(|st| r.1.value >= st.min_value)
                                .max_by(|a, b| a.min_value.total_cmp(&b.min_value))
                        });
                        match matched {
                            Some(st) => Some(st),
                            None if is_forced_shown => layer
                                .stages
                                .iter()
                                .min_by(|a, b| a.min_value.total_cmp(&b.min_value)),
                            None => None,
                        }
                    } else {
                        None
                    };
                    if !layer.stages.is_empty() && chosen_stage.is_none() {
                        continue;
                    }
                    if let Some(st) = chosen_stage {
                        if st.frame_count == 0 || st.frame_start >= frames.len() {
                            continue;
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
                        continue;
                    }
                    let chosen = if let Some(fps) = stage_fps {
                        let frame_ms = 1000.0 / (fps.clamp(0.5, 20.0) as f64);
                        let total_cycle = frame_ms * (slice.len() as f64);
                        let entry = self.layer_elapsed_ms.entry(layer.id.clone()).or_insert(0.0);
                        *entry = (*entry + (dt_ms as f64)) % total_cycle.max(1.0);
                        ((*entry / frame_ms) as usize).min(slice.len() - 1)
                    } else {
                        let total_cycle: u32 = slice.iter().map(|(_, ms)| (*ms).max(80)).sum();
                        let entry = self.layer_elapsed_ms.entry(layer.id.clone()).or_insert(0.0);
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
                    let mult = if layer.playback == LayerPlaybackMode::Speed {
                        let lo = layer.speed_range[0].max(0.2);
                        let hi = layer.speed_range[1].max(lo);
                        (lo + (hi - lo) * ratio) as f64
                    } else {
                        1.0
                    };
                    let total_cycle: u32 = frames.iter().map(|(_, ms)| (*ms).max(80)).sum();
                    let entry = self.layer_elapsed_ms.entry(layer.id.clone()).or_insert(0.0);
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
            };

            let (ref raw_frame, _) = frames[frame_idx % frames.len()];

            let eff_palette = override_tint
                .or_else(|| ov.and_then(|o| o.tint_palette))
                .unwrap_or(layer.tint_palette);
            let tinted_frame = if eff_palette != TintPalette::None {
                let eff_tint_metric = ov
                    .and_then(|o| o.tint_metric.as_ref().map(|m| m.as_deref()))
                    .unwrap_or(layer.tint_metric.as_deref());
                let resolved_tint_val: Option<f64> = if override_tint.is_some() {
                    None
                } else if let Some(tkey) = eff_tint_metric {
                    snapshot
                        .and_then(|s| s.metrics.get(tkey).filter(|m| m.available))
                        .map(|m| m.value)
                } else if eff_metric.is_some() {
                    metric_reading.as_ref().map(|r| r.1.value)
                } else {
                    None
                };
                let has_tint_binding = eff_tint_metric.is_some() || eff_metric.is_some();

                if eff_palette == TintPalette::Custom && override_tint.is_none() {
                    if layer.tint_stops.is_empty() {
                        raw_frame.clone()
                    } else if let Some(val) = resolved_tint_val {
                        apply_custom_tint_stops(raw_frame, &layer.tint_stops, val)
                    } else if !has_tint_binding {
                        let fallback_val = layer
                            .tint_stops
                            .iter()
                            .map(|s| s.value)
                            .fold(f64::NEG_INFINITY, f64::max);
                        apply_custom_tint_stops(raw_frame, &layer.tint_stops, fallback_val)
                    } else {
                        raw_frame.clone()
                    }
                } else {
                    let tint_ratio = if override_tint.is_some() {
                        1.0
                    } else if let Some(val) = resolved_tint_val {
                        normalized_range(val, layer.tint_range)
                    } else if !has_tint_binding {
                        0.8
                    } else {
                        0.0
                    };
                    if matches!(eff_palette, TintPalette::Thermal | TintPalette::AlertRed)
                        && tint_ratio >= 0.72
                    {
                        is_hot = true;
                    }
                    apply_palette_tint(raw_frame, eff_palette, tint_ratio)
                }
            } else {
                raw_frame.clone()
            };

            let eff_opacity = if let Some(okey) = layer.opacity_metric.as_deref() {
                if let Some(m) = snapshot.and_then(|s| s.metrics.get(okey).filter(|m| m.available))
                {
                    let op_ratio = normalized_range(m.value, layer.opacity_metric_range);
                    let out = layer.opacity_output_range;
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
            image: canvas,
            is_alert: composite_alert,
            is_hot,
            active_composites,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pacespirit_telemetry::RawTelemetrySample;

    fn make_snap(cpu: f64, mem: f64, temp_cpu: f64) -> TelemetrySnapshot {
        TelemetrySnapshot::from_raw(RawTelemetrySample {
            timestamp: 1,
            platform: "windows".into(),
            elevated: false,
            cpu_usage: Some((cpu, "test".into())),
            gpu_usage: Some((10.0, "test".into())),
            memory: Some((mem * 163.84, 16384.0, mem, "test".into())),
            disk_usage: None,
            disk_read_mbps: None,
            disk_write_mbps: None,
            net_rx_kbps: None,
            net_tx_kbps: None,
            net_total_mbps: None,
            battery: None,
            temperatures: vec![],
            temp_cpu_c: Some((temp_cpu, "test".into())),
            temp_gpu_c: None,
            fans: vec![],
            fan_rpm: None,
            diagnostics: vec![],
        })
    }

    fn solid_img(w: u32, h: u32, rgba: [u8; 4]) -> RgbaImage {
        let mut img = RgbaImage::new_transparent(w, h);
        for y in 0..h {
            for x in 0..w {
                img.set_pixel(x, y, rgba);
            }
        }
        img
    }

    #[test]
    fn level_frame_and_composite_rules_control_layer_visibility() {
        let def = SceneDef {
            width: 64,
            height: 64,
            layers: vec![
                SceneLayerDef {
                    id: "hero".into(),
                    name: "Hero".into(),
                    enabled: true,
                    x: 0,
                    y: 0,
                    scale: 1.0,
                    z_index: 0,
                    opacity: 1.0,
                    frames: vec![FrameDef::Simple("h1.png".into())],
                    metric: Some("cpu.usage".into()),
                    fallback: None,
                    playback: LayerPlaybackMode::Speed,
                    speed_range: [1.0, 3.0],
                    level_range: [0.0, 100.0],
                    visible_gte: None,
                    visible_lte: None,
                    only_when_composite: false,
                    tint_metric: Some("temp.cpu".into()),
                    tint_palette: TintPalette::Thermal,
                    tint_range: [45.0, 85.0],
                    tint_stops: vec![],
                    stages: vec![],
                    opacity_metric: None,
                    opacity_metric_range: [0.0, 100.0],
                    opacity_output_range: [0.2, 1.0],
                },
                SceneLayerDef {
                    id: "sweat".into(),
                    name: "Sweat".into(),
                    enabled: true,
                    x: 40,
                    y: 4,
                    scale: 1.0,
                    z_index: 1,
                    opacity: 1.0,
                    frames: vec![
                        FrameDef::Simple("s1.png".into()),
                        FrameDef::Simple("s2.png".into()),
                    ],
                    metric: Some("mem.usage".into()),
                    fallback: None,
                    playback: LayerPlaybackMode::LevelFrame,
                    speed_range: [1.0, 1.0],
                    level_range: [50.0, 100.0],
                    visible_gte: Some(60.0),
                    visible_lte: None,
                    only_when_composite: false,
                    tint_metric: None,
                    tint_palette: TintPalette::None,
                    tint_range: [0.0, 100.0],
                    tint_stops: vec![],
                    stages: vec![],
                    opacity_metric: None,
                    opacity_metric_range: [0.0, 100.0],
                    opacity_output_range: [0.2, 1.0],
                },
                SceneLayerDef {
                    id: "fire".into(),
                    name: "Fire".into(),
                    enabled: true,
                    x: 8,
                    y: 8,
                    scale: 1.0,
                    z_index: 2,
                    opacity: 1.0,
                    frames: vec![FrameDef::Simple("f1.png".into())],
                    metric: None,
                    fallback: None,
                    playback: LayerPlaybackMode::Loop,
                    speed_range: [1.0, 1.0],
                    level_range: [0.0, 100.0],
                    visible_gte: None,
                    visible_lte: None,
                    only_when_composite: true,
                    tint_metric: None,
                    tint_palette: TintPalette::None,
                    tint_range: [0.0, 100.0],
                    tint_stops: vec![],
                    stages: vec![],
                    opacity_metric: None,
                    opacity_metric_range: [0.0, 100.0],
                    opacity_output_range: [0.2, 1.0],
                },
            ],
            composite_rules: vec![CompositeRuleDef {
                id: "burn".into(),
                name: "满载着火".into(),
                enabled: true,
                match_mode: CompositeMatchMode::All,
                conditions: vec![
                    CompositeCondition {
                        metric: "cpu.usage".into(),
                        op: ConditionOp::Gte,
                        value: 80.0,
                    },
                    CompositeCondition {
                        metric: "temp.cpu".into(),
                        op: ConditionOp::Gte,
                        value: 80.0,
                    },
                ],
                show_layers: vec!["fire".into()],
                hide_layers: vec![],
                override_tint: None,
                trigger_alert_halo: true,
            }],
        };

        let mut layer_frames = HashMap::new();
        layer_frames.insert("hero".into(), vec![(solid_img(16, 16, [40, 210, 200, 255]), 300)]);
        layer_frames.insert(
            "sweat".into(),
            vec![
                (solid_img(8, 8, [80, 160, 255, 255]), 300),
                (solid_img(8, 8, [0, 80, 255, 255]), 300),
            ],
        );
        layer_frames.insert("fire".into(), vec![(solid_img(8, 8, [255, 70, 20, 255]), 200)]);

        let loaded = LoadedScene { def, layer_frames };
        let mut rt = SceneRuntime::default();

        // Low load: sweat hidden, fire hidden
        let r1 = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 35.0, 40.0)), 100);
        assert_eq!(r1.image.get_pixel(40, 4), [0, 0, 0, 0]);
        assert_eq!(r1.image.get_pixel(8, 8), [40, 210, 200, 255]);
        assert!(!r1.is_alert);

        // High mem -> sweat shows frame 1 (dark blue); CPU+Temp>=80 -> fire shows + alert halo
        let r2 = rt.render_scene(&loaded, None, Some(&make_snap(90.0, 95.0, 86.0)), 100);
        assert_eq!(r2.image.get_pixel(40, 4), [0, 80, 255, 255]);
        assert_eq!(r2.image.get_pixel(8, 8), [255, 70, 20, 255]);
        assert!(r2.is_alert);
        assert!(r2.is_hot);
        assert_eq!(r2.active_composites, vec!["满载着火".to_string()]);

        // Client basic override disables sweat layer and changes hero tint to NeonPurple
        let mut ov_map = HashMap::new();
        ov_map.insert(
            "sweat".to_string(),
            SceneLayerOverride {
                enabled: Some(false),
                ..Default::default()
            },
        );
        ov_map.insert(
            "hero".to_string(),
            SceneLayerOverride {
                tint_palette: Some(TintPalette::NeonPurple),
                ..Default::default()
            },
        );
        let ov = ScenePackOverride {
            layer_overrides: ov_map,
            composite_enabled: HashMap::new(),
        };
        let r3 = rt.render_scene(&loaded, Some(&ov), Some(&make_snap(50.0, 95.0, 82.0)), 100);
        assert_eq!(r3.image.get_pixel(40, 4), [0, 0, 0, 0]);
        assert!(r3.image.get_pixel(0, 0)[0] > 40);
    }

    #[test]
    fn palette_tint_preserves_dark_outline() {
        let mut img = RgbaImage::new_transparent(2, 1);
        img.set_pixel(0, 0, [18, 22, 34, 255]);
        img.set_pixel(1, 0, [50, 220, 210, 255]);
        let tinted = apply_palette_tint(&img, TintPalette::AlertRed, 1.0);
        assert_eq!(tinted.get_pixel(0, 0), [18, 22, 34, 255]);
        assert!(tinted.get_pixel(1, 0)[0] > 140);
    }

    #[test]
    fn stage_anim_and_dynamic_opacity_drive_layer_output() {
        let def = SceneDef {
            width: 32,
            height: 32,
            layers: vec![
                SceneLayerDef {
                    id: "sweat_stages".into(),
                    name: "Sweat Stages".into(),
                    enabled: true,
                    x: 0,
                    y: 0,
                    scale: 1.0,
                    z_index: 0,
                    opacity: 1.0,
                    frames: vec![
                        FrameDef::Simple("low_1.png".into()),
                        FrameDef::Simple("low_2.png".into()),
                        FrameDef::Simple("high_1.png".into()),
                        FrameDef::Simple("high_2.png".into()),
                    ],
                    metric: Some("temp.cpu".into()),
                    fallback: None,
                    playback: LayerPlaybackMode::StageAnim,
                    speed_range: [1.0, 1.0],
                    level_range: [0.0, 100.0],
                    visible_gte: None,
                    visible_lte: None,
                    only_when_composite: false,
                    tint_metric: None,
                    tint_palette: TintPalette::None,
                    tint_range: [0.0, 100.0],
                    tint_stops: vec![],
                    stages: vec![
                        LayerStageDef {
                            name: "少汗".into(),
                            min_value: 50.0,
                            frame_start: 0,
                            frame_count: 2,
                            fps: Some(5.0),
                        },
                        LayerStageDef {
                            name: "大汗".into(),
                            min_value: 75.0,
                            frame_start: 2,
                            frame_count: 2,
                            fps: Some(10.0),
                        },
                        LayerStageDef {
                            name: "待加帧".into(),
                            min_value: 95.0,
                            frame_start: 4,
                            frame_count: 0,
                            fps: Some(5.0),
                        },
                    ],
                    opacity_metric: None,
                    opacity_metric_range: [0.0, 100.0],
                    opacity_output_range: [0.2, 1.0],
                },
                SceneLayerDef {
                    id: "fade_in".into(),
                    name: "Fade In".into(),
                    enabled: true,
                    x: 10,
                    y: 0,
                    scale: 1.0,
                    z_index: 1,
                    opacity: 1.0,
                    frames: vec![FrameDef::Simple("fi.png".into())],
                    metric: None,
                    fallback: None,
                    playback: LayerPlaybackMode::Loop,
                    speed_range: [1.0, 1.0],
                    level_range: [0.0, 100.0],
                    visible_gte: None,
                    visible_lte: None,
                    only_when_composite: false,
                    tint_metric: None,
                    tint_palette: TintPalette::None,
                    tint_range: [0.0, 100.0],
                    tint_stops: vec![],
                    stages: vec![],
                    opacity_metric: Some("mem.usage".into()),
                    opacity_metric_range: [20.0, 80.0],
                    opacity_output_range: [0.0, 1.0],
                },
                SceneLayerDef {
                    id: "fade_out".into(),
                    name: "Fade Out".into(),
                    enabled: true,
                    x: 20,
                    y: 0,
                    scale: 1.0,
                    z_index: 2,
                    opacity: 1.0,
                    frames: vec![FrameDef::Simple("fo.png".into())],
                    metric: None,
                    fallback: None,
                    playback: LayerPlaybackMode::Loop,
                    speed_range: [1.0, 1.0],
                    level_range: [0.0, 100.0],
                    visible_gte: None,
                    visible_lte: None,
                    only_when_composite: false,
                    tint_metric: None,
                    tint_palette: TintPalette::None,
                    tint_range: [0.0, 100.0],
                    tint_stops: vec![],
                    stages: vec![],
                    opacity_metric: Some("mem.usage".into()),
                    opacity_metric_range: [20.0, 80.0],
                    opacity_output_range: [1.0, 0.2],
                },
            ],
            composite_rules: vec![],
        };
        assert!(validate_scene_def(&def).is_ok());

        let mut layer_frames = HashMap::new();
        layer_frames.insert(
            "sweat_stages".into(),
            vec![
                (solid_img(4, 4, [60, 160, 255, 255]), 200),
                (solid_img(4, 4, [90, 180, 255, 255]), 200),
                (solid_img(4, 4, [255, 80, 20, 255]), 200),
                (solid_img(4, 4, [255, 40, 10, 255]), 200),
            ],
        );
        layer_frames.insert("fade_in".into(), vec![(solid_img(4, 4, [10, 220, 80, 255]), 200)]);
        layer_frames.insert("fade_out".into(), vec![(solid_img(4, 4, [200, 200, 40, 255]), 200)]);

        let loaded = LoadedScene { def, layer_frames };
        let mut rt = SceneRuntime::default();

        // Below lowest threshold (temp=40 < 50): sweat_stages hidden; mem=20 -> fade_in alpha=0, fade_out alpha=255
        let r0 = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 20.0, 40.0)), 50);
        assert_eq!(r0.image.get_pixel(0, 0), [0, 0, 0, 0]);
        assert_eq!(r0.image.get_pixel(10, 0)[3], 0);
        assert_eq!(r0.image.get_pixel(20, 0)[3], 255);

        // Stage 1 (temp=60 in 50..75): blue slice; mem=50 -> fade_in alpha~128, fade_out alpha~153
        let r1 = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 50.0, 60.0)), 50);
        assert_eq!(r1.image.get_pixel(0, 0), [60, 160, 255, 255]);
        let a_in = r1.image.get_pixel(10, 0)[3];
        let a_out = r1.image.get_pixel(20, 0)[3];
        assert!(a_in > 110 && a_in < 145, "expected mid fade-in alpha, got {a_in}");
        assert!(a_out > 135 && a_out < 170, "expected mid fade-out alpha, got {a_out}");

        // Advance time inside Stage 1 to hit frame 1 of low slice
        let r1b = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 50.0, 60.0)), 210);
        assert_eq!(r1b.image.get_pixel(0, 0), [90, 180, 255, 255]);

        // Stage 2 (temp=80 >= 75, fps=10 -> 100ms per frame): orange/red slice; mem=80 -> fade_in=255, fade_out~51
        let r2 = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 80.0, 80.0)), 10);
        assert!(r2.image.get_pixel(0, 0)[0] == 255);
        assert_eq!(r2.image.get_pixel(10, 0)[3], 255);
        let a_out2 = r2.image.get_pixel(20, 0)[3];
        assert!(a_out2 >= 45 && a_out2 <= 56, "expected ~0.2 alpha (51), got {a_out2}");

        // Empty stage (temp=98 >= 95, frame_count=0) renders safely as transparent without panicking
        let r3 = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 80.0, 98.0)), 10);
        assert_eq!(r3.image.get_pixel(0, 0), [0, 0, 0, 0]);
    }

    #[test]
    fn custom_tint_stops_and_inherited_tint_range_work_correctly() {
        let mut img = RgbaImage::new_transparent(2, 1);
        img.set_pixel(0, 0, [20, 24, 38, 255]); // dark outline preserved
        img.set_pixel(1, 0, [100, 100, 100, 255]); // neutral gray interior

        let stops = vec![
            TintStopDef {
                value: 20.0,
                color: "#00ff00".into(),
                strength: 0.0,
            },
            TintStopDef {
                value: 60.0,
                color: "#0000ff".into(),
                strength: 0.5,
            },
            TintStopDef {
                value: 90.0,
                color: "#ff0000".into(),
                strength: 1.0,
            },
        ];

        // Below min stop -> strength 0.0 leaves pixel unchanged
        let below = apply_custom_tint_stops(&img, &stops, 10.0);
        assert_eq!(below.get_pixel(0, 0), [20, 24, 38, 255]);
        assert_eq!(below.get_pixel(1, 0), [100, 100, 100, 255]);

        // Midpoint between 60 (#0000ff, 0.5) and 90 (#ff0000, 1.0) at 75 -> target ~ [127.5, 0, 127.5], strength 0.75
        let mid = apply_custom_tint_stops(&img, &stops, 75.0);
        assert_eq!(mid.get_pixel(0, 0), [20, 24, 38, 255]);
        let p = mid.get_pixel(1, 0);
        assert!(p[0] > 110 && p[2] > 110 && p[1] < 35, "unexpected mid RGB: {:?}", p);

        // Above max stop -> full red
        let high = apply_custom_tint_stops(&img, &stops, 100.0);
        assert_eq!(high.get_pixel(1, 0), [255, 0, 0, 255]);

        // Inherited tint_metric (None) uses tint_range [40, 80] rather than level_range [0, 100]
        let def = SceneDef {
            width: 32,
            height: 32,
            layers: vec![
                SceneLayerDef {
                    id: "custom_layer".into(),
                    name: "Custom".into(),
                    enabled: true,
                    x: 0,
                    y: 0,
                    scale: 1.0,
                    z_index: 0,
                    opacity: 1.0,
                    frames: vec![FrameDef::Simple("c.png".into())],
                    metric: Some("cpu.usage".into()),
                    fallback: None,
                    playback: LayerPlaybackMode::Loop,
                    speed_range: [1.0, 1.0],
                    level_range: [0.0, 100.0],
                    visible_gte: None,
                    visible_lte: None,
                    only_when_composite: false,
                    tint_metric: None,
                    tint_palette: TintPalette::Custom,
                    tint_range: [40.0, 80.0],
                    tint_stops: stops,
                    stages: vec![],
                    opacity_metric: None,
                    opacity_metric_range: [0.0, 100.0],
                    opacity_output_range: [0.2, 1.0],
                },
                SceneLayerDef {
                    id: "inherited_builtin".into(),
                    name: "Inherited Builtin".into(),
                    enabled: true,
                    x: 4,
                    y: 0,
                    scale: 1.0,
                    z_index: 1,
                    opacity: 1.0,
                    frames: vec![FrameDef::Simple("b.png".into())],
                    metric: Some("cpu.usage".into()),
                    fallback: None,
                    playback: LayerPlaybackMode::Loop,
                    speed_range: [1.0, 1.0],
                    level_range: [0.0, 100.0],
                    visible_gte: None,
                    visible_lte: None,
                    only_when_composite: false,
                    tint_metric: None,
                    tint_palette: TintPalette::AlertRed,
                    tint_range: [80.0, 100.0],
                    tint_stops: vec![],
                    stages: vec![],
                    opacity_metric: None,
                    opacity_metric_range: [0.0, 100.0],
                    opacity_output_range: [0.2, 1.0],
                },
            ],
            composite_rules: vec![],
        };
        assert!(validate_scene_def(&def).is_ok());

        let json = serde_json::to_string(&def).unwrap();
        let roundtrip: SceneDef = serde_json::from_str(&json).unwrap();
        assert_eq!(roundtrip.layers[0].tint_palette, TintPalette::Custom);
        assert_eq!(roundtrip.layers[0].tint_stops.len(), 3);

        let mut layer_frames = HashMap::new();
        layer_frames.insert("custom_layer".into(), vec![(solid_img(2, 2, [100, 100, 100, 255]), 200)]);
        layer_frames.insert(
            "inherited_builtin".into(),
            vec![(solid_img(2, 2, [100, 100, 100, 255]), 200)],
        );
        let loaded = LoadedScene { def: roundtrip, layer_frames };
        let mut rt = SceneRuntime::default();

        // cpu=60 -> custom_layer matches stop(60) = #0000ff @ 0.5; inherited_builtin (<80) has 0 tint
        let out = rt.render_scene(&loaded, None, Some(&make_snap(60.0, 50.0, 45.0)), 50);
        let c_px = out.image.get_pixel(0, 0);
        assert!(c_px[2] > 160 && c_px[0] < 60, "expected blue tint at cpu=60, got {:?}", c_px);
        assert_eq!(out.image.get_pixel(4, 0), [100, 100, 100, 255]);

        // Fallback sensor (fan.rpm unavailable -> temp.cpu=90 -> ratio ~0.818) drives speed scaling properly
        let fan_def = SceneDef {
            width: 32,
            height: 32,
            layers: vec![SceneLayerDef {
                id: "pinwheel".into(),
                name: "Pinwheel".into(),
                enabled: true,
                x: 0,
                y: 0,
                scale: 1.0,
                z_index: 0,
                opacity: 1.0,
                frames: vec![
                    FrameDef::Simple("p1.png".into()),
                    FrameDef::Simple("p2.png".into()),
                ],
                metric: Some("fan.rpm".into()),
                fallback: Some("temp.cpu".into()),
                playback: LayerPlaybackMode::Speed,
                speed_range: [0.5, 4.0],
                level_range: [0.0, 4000.0],
                visible_gte: None,
                visible_lte: None,
                only_when_composite: false,
                tint_metric: None,
                tint_palette: TintPalette::None,
                tint_range: [45.0, 85.0],
                tint_stops: vec![],
                stages: vec![],
                opacity_metric: None,
                opacity_metric_range: [0.0, 100.0],
                opacity_output_range: [0.2, 1.0],
            }],
            composite_rules: vec![],
        };
        let mut fan_frames = HashMap::new();
        fan_frames.insert(
            "pinwheel".into(),
            vec![
                (solid_img(4, 4, [10, 200, 250, 255]), 200),
                (solid_img(4, 4, [250, 180, 20, 255]), 200),
            ],
        );
        let loaded_fan = LoadedScene {
            def: fan_def,
            layer_frames: fan_frames,
        };
        let mut fan_rt = SceneRuntime::default();
        // With temp.cpu=90 (ratio ~0.818 -> speed ~3.36x), dt=80ms advances ~269ms -> enters frame 1!
        let fan_out = fan_rt.render_scene(&loaded_fan, None, Some(&make_snap(20.0, 50.0, 90.0)), 80);
        assert_eq!(fan_out.image.get_pixel(0, 0), [250, 180, 20, 255]);
    }
}
