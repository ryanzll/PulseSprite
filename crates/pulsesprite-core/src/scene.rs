use crate::availability::UnavailablePolicy;
use crate::bindings::resolve_metric;
use crate::compositor::RgbaImage;
use crate::manifest::{validate_safe_filename, FrameDef};
use pulsesprite_telemetry::TelemetrySnapshot;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub(crate) fn default_true() -> bool {
    true
}

pub(crate) fn default_scale() -> f32 {
    1.0
}

pub(crate) fn default_opacity() -> f32 {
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

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum TintCurveMode {
    #[default]
    Linear,
    Step,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TintStopDef {
    pub value: f64,
    pub color: String,
    #[serde(default = "default_tint_strength")]
    pub strength: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SceneStageOverrideDef {
    pub min_value: f64,
    pub stage_index: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SpeedStopDef {
    pub value: f64,
    pub speed_pct: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SceneLayerKind {
    #[default]
    Sprite,
    Tint,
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

/// A pack-level animation: frames (optionally with several size variants each) plus how the
/// 0-100% intensity of whatever metric drives it maps to the visible effect. It never chooses a
/// metric; layers (desktop sprite or tray) reference an animation and bind a metric to it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnimationDef {
    #[serde(default)]
    pub name: String,
    /// Pack folder holding the frame files (default `scene/animations/<id>`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
    pub frames: Vec<FrameDef>,
    #[serde(default)]
    pub playback: LayerPlaybackMode,
    #[serde(default = "default_speed_range")]
    pub speed_range: [f32; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps_range: Option<[f32; 2]>,
    #[serde(default = "default_level_range")]
    pub level_range: [f64; 2],
    #[serde(default)]
    pub stages: Vec<LayerStageDef>,
}

impl AnimationDef {
    /// Copies the animation's frames and playback mapping into a layer that plays it.
    pub fn apply_to_layer(&self, layer: &mut SceneLayerDef) {
        layer.frames = self.frames.clone();
        layer.playback = self.playback;
        layer.speed_range = self.speed_range;
        layer.fps_range = self.fps_range;
        layer.level_range = self.level_range;
        layer.stages = self.stages.clone();
    }

    pub fn resolved_dir(&self, id: &str) -> String {
        self.dir.clone().unwrap_or_else(|| format!("scene/animations/{id}"))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SceneLayerDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: SceneLayerKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_layer_id: Option<String>,
    /// Id of the pack animation (frames + intensity->effect mapping) this layer plays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<String>,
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
    #[serde(default)]
    pub frames: Vec<FrameDef>,
    #[serde(default)]
    pub metric: Option<String>,
    #[serde(default)]
    pub playback: LayerPlaybackMode,
    #[serde(default = "default_speed_range")]
    pub speed_range: [f32; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps_range: Option<[f32; 2]>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metric: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_gte: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_lte: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint_metric: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint_palette: Option<TintPalette>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint_stops: Option<Vec<TintStopDef>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint_mode: Option<TintCurveMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage_min_values: Option<Vec<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_stages: Option<Vec<SceneStageOverrideDef>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_range: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps_range: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_stops: Option<Vec<SpeedStopDef>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity_metric: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linear_pct_range: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linear_stage_range: Option<[usize; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity_output_range: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_normalized: Option<bool>,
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
    /// Base image (the manifest `file`) and duration of every frame, per layer.
    pub layer_frames: HashMap<String, Vec<(RgbaImage, u32)>>,
}

impl LoadedScene {
    pub fn new(def: SceneDef, layer_frames: HashMap<String, Vec<(RgbaImage, u32)>>) -> Self {
        Self {
            def,
            layer_frames,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SceneFrameResult {
    pub image: RgbaImage,
    /// Frame index shown by every sprite layer drawn in this render.
    pub layer_frame_indices: HashMap<String, usize>,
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
        if layer.kind == SceneLayerKind::Sprite && layer.frames.is_empty() {
            return Err(format!("scene layer '{}' has no frames", layer.id));
        }
        for f in &layer.frames {
            validate_safe_filename(f.file())?;
            for (_, name) in f.size_variants() {
                validate_safe_filename(name)?;
            }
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

/// Upgrade legacy `Sprite` layers that still carry embedded `tint_palette != None`
/// into separate companion `SceneLayerKind::Tint` layers targeting those sprites.
pub fn upgrade_embedded_layer_tints(scene: &mut SceneDef) {
    let mut existing_ids: HashSet<String> = scene.layers.iter().map(|l| l.id.clone()).collect();
    let mut upgraded = Vec::with_capacity(scene.layers.len() + 2);
    for mut layer in scene.layers.drain(..) {
        if layer.kind == SceneLayerKind::Sprite && layer.tint_palette != TintPalette::None {
            let base = format!("{}_tint", layer.id);
            let mut tint_id = base.clone();
            let mut idx = 2usize;
            while !existing_ids.insert(tint_id.clone()) {
                tint_id = format!("{base}_{idx}");
                idx += 1;
            }
            let tint_name = if layer.name.contains("染色") {
                layer.name.clone()
            } else {
                format!("{} · 本体染色", layer.name)
            };
            let tint_metric = layer.tint_metric.clone().or_else(|| layer.metric.clone());
            let tint_layer = SceneLayerDef {
                id: tint_id,
                name: tint_name,
                kind: SceneLayerKind::Tint,
                target_layer_id: Some(layer.id.clone()),
                animation: None,
                enabled: layer.enabled,
                x: 0,
                y: 0,
                scale: 1.0,
                z_index: layer.z_index,
                opacity: 1.0,
                frames: Vec::new(),
                metric: tint_metric,
                playback: LayerPlaybackMode::Loop,
                speed_range: default_speed_range(),
                fps_range: None,
                level_range: default_level_range(),
                visible_gte: layer.visible_gte,
                visible_lte: layer.visible_lte,
                only_when_composite: layer.only_when_composite,
                tint_metric: None,
                tint_palette: layer.tint_palette,
                tint_range: layer.tint_range,
                tint_stops: std::mem::take(&mut layer.tint_stops),
                stages: Vec::new(),
                opacity_metric: None,
                opacity_metric_range: default_level_range(),
                opacity_output_range: default_opacity_output_range(),
            };
            layer.tint_palette = TintPalette::None;
            layer.tint_metric = None;
            upgraded.push(layer);
            upgraded.push(tint_layer);
        } else {
            upgraded.push(layer);
        }
    }
    scene.layers = upgraded;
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
        let recolored = crate::compositor::blend_tint_pixel([px[0], px[1], px[2]], target_rgb, s);
        px[0] = recolored[0];
        px[1] = recolored[1];
        px[2] = recolored[2];
    }
    RgbaImage {
        width: img.width,
        height: img.height,
        rgba: out,
    }
}

/// Applies custom multi-stop tinting using either smooth linear interpolation or hard threshold
/// steps while strictly preserving dark outlines (`r < 64 && g < 64 && b < 64`).
pub fn apply_custom_tint_stops_with_mode(
    img: &RgbaImage,
    stops: &[TintStopDef],
    val: f64,
    mode: TintCurveMode,
) -> RgbaImage {
    let mut valid: Vec<(f64, [f32; 3], f32)> = stops
        .iter()
        .filter_map(|s| parse_hex_rgb(&s.color).map(|rgb| (s.value, rgb, s.strength.clamp(0.0, 1.0))))
        .collect();
    if valid.is_empty() {
        return img.clone();
    }
    valid.sort_by(|a, b| a.0.total_cmp(&b.0));

    let (target_rgb, strength) = if mode == TintCurveMode::Step {
        let chosen = valid
            .iter()
            .copied()
            .filter(|s| val >= s.0)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or(valid[0]);
        (chosen.1, chosen.2)
    } else if val <= valid[0].0 {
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

/// Applies smooth multi-stop custom color gradient tinting for a metric value while
/// strictly preserving dark outlines (`r < 64 && g < 64 && b < 64`).
pub fn apply_custom_tint_stops(img: &RgbaImage, stops: &[TintStopDef], val: f64) -> RgbaImage {
    apply_custom_tint_stops_with_mode(img, stops, val, TintCurveMode::Linear)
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

#[cfg(test)]
mod tests {
    use super::*;
    use pulsesprite_telemetry::RawTelemetrySample;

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
            fan_cpu_rpm: None,
            fan_sys_rpm: None,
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
                    kind: SceneLayerKind::Sprite,
                    target_layer_id: None,
                    animation: None,
                    enabled: true,
                    x: 0,
                    y: 0,
                    scale: 1.0,
                    z_index: 0,
                    opacity: 1.0,
                    frames: vec![FrameDef::Simple("h1.png".into())],
                    metric: Some("cpu.usage".into()),
                    playback: LayerPlaybackMode::Speed,
                    speed_range: [1.0, 3.0],
                fps_range: None,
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
                    kind: SceneLayerKind::Sprite,
                    target_layer_id: None,
                    animation: None,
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
                    playback: LayerPlaybackMode::LevelFrame,
                    speed_range: [1.0, 1.0],
                fps_range: None,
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
                    kind: SceneLayerKind::Sprite,
                    target_layer_id: None,
                    animation: None,
                    enabled: true,
                    x: 8,
                    y: 8,
                    scale: 1.0,
                    z_index: 2,
                    opacity: 1.0,
                    frames: vec![FrameDef::Simple("f1.png".into())],
                    metric: None,
                    playback: LayerPlaybackMode::Loop,
                    speed_range: [1.0, 1.0],
                fps_range: None,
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

        let loaded = LoadedScene::new(def, layer_frames);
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
                    kind: SceneLayerKind::Sprite,
                    target_layer_id: None,
                    animation: None,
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
                    playback: LayerPlaybackMode::StageAnim,
                    speed_range: [1.0, 1.0],
                fps_range: None,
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
                    kind: SceneLayerKind::Sprite,
                    target_layer_id: None,
                    animation: None,
                    enabled: true,
                    x: 10,
                    y: 0,
                    scale: 1.0,
                    z_index: 1,
                    opacity: 1.0,
                    frames: vec![FrameDef::Simple("fi.png".into())],
                    metric: None,
                    playback: LayerPlaybackMode::Loop,
                    speed_range: [1.0, 1.0],
                fps_range: None,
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
                    kind: SceneLayerKind::Sprite,
                    target_layer_id: None,
                    animation: None,
                    enabled: true,
                    x: 20,
                    y: 0,
                    scale: 1.0,
                    z_index: 2,
                    opacity: 1.0,
                    frames: vec![FrameDef::Simple("fo.png".into())],
                    metric: None,
                    playback: LayerPlaybackMode::Loop,
                    speed_range: [1.0, 1.0],
                fps_range: None,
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

        let loaded = LoadedScene::new(def, layer_frames);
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

        // Above max stop -> pure red (luminance-preserving)
        let high = apply_custom_tint_stops(&img, &stops, 100.0);
        let hp = high.get_pixel(1, 0);
        assert!(hp[0] >= 200 && hp[1] <= 10 && hp[2] <= 10 && hp[3] == 255, "unexpected high RGB: {hp:?}");

        // Inherited tint_metric (None) uses tint_range [40, 80] rather than level_range [0, 100]
        let def = SceneDef {
            width: 32,
            height: 32,
            layers: vec![
                SceneLayerDef {
                    id: "custom_layer".into(),
                    name: "Custom".into(),
                    kind: SceneLayerKind::Sprite,
                    target_layer_id: None,
                    animation: None,
                    enabled: true,
                    x: 0,
                    y: 0,
                    scale: 1.0,
                    z_index: 0,
                    opacity: 1.0,
                    frames: vec![FrameDef::Simple("c.png".into())],
                    metric: Some("cpu.usage".into()),
                    playback: LayerPlaybackMode::Loop,
                    speed_range: [1.0, 1.0],
                fps_range: None,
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
                    kind: SceneLayerKind::Sprite,
                    target_layer_id: None,
                    animation: None,
                    enabled: true,
                    x: 4,
                    y: 0,
                    scale: 1.0,
                    z_index: 1,
                    opacity: 1.0,
                    frames: vec![FrameDef::Simple("b.png".into())],
                    metric: Some("cpu.usage".into()),
                    playback: LayerPlaybackMode::Loop,
                    speed_range: [1.0, 1.0],
                fps_range: None,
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
        let loaded = LoadedScene::new(roundtrip, layer_frames);
        let mut rt = SceneRuntime::default();

        // cpu=60 -> custom_layer matches stop(60) = #0000ff @ 0.5; inherited_builtin (<80) has 0 tint
        let out = rt.render_scene(&loaded, None, Some(&make_snap(60.0, 50.0, 45.0)), 50);
        let c_px = out.image.get_pixel(0, 0);
        assert!(c_px[2] > 160 && c_px[0] < 60, "expected blue tint at cpu=60, got {:?}", c_px);
        assert_eq!(out.image.get_pixel(4, 0), [100, 100, 100, 255]);

        // Fallback sensor (fan.cpu unavailable -> temp.cpu=90 -> ratio ~0.818) drives speed scaling properly
        let fan_def = SceneDef {
            width: 32,
            height: 32,
            layers: vec![SceneLayerDef {
                id: "pinwheel".into(),
                name: "Pinwheel".into(),
                kind: SceneLayerKind::Sprite,
                target_layer_id: None,
                animation: None,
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
                metric: Some("temp.cpu".into()),
                playback: LayerPlaybackMode::Speed,
                speed_range: [0.5, 4.0],
                fps_range: None,
                level_range: [0.0, 110.0],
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
        let loaded_fan = LoadedScene::new(fan_def, fan_frames);
        let mut fan_rt = SceneRuntime::default();
        // With temp.cpu=90 (ratio ~0.818 -> speed ~3.36x), dt=80ms advances ~269ms -> enters frame 1!
        let fan_out = fan_rt.render_scene(&loaded_fan, None, Some(&make_snap(20.0, 50.0, 90.0)), 80);
        assert_eq!(fan_out.image.get_pixel(0, 0), [250, 180, 20, 255]);

        // Test cross-metric normalized override + custom stage_min_values + tint_stops override
        let mut ov = ScenePackOverride::default();
        ov.layer_overrides.insert(
            "pinwheel".into(),
            SceneLayerOverride {
                metric: Some(Some("cpu.usage".into())),
                speed_range: Some([2.0, 6.0]),
                tint_palette: Some(TintPalette::Custom),
                tint_stops: Some(vec![
                    TintStopDef {
                        value: 0.0,
                        color: "#00ff00".into(),
                        strength: 0.0,
                    },
                    TintStopDef {
                        value: 100.0,
                        color: "#ff0000".into(),
                        strength: 1.0,
                    },
                ]),
                use_normalized: Some(true),
                ..Default::default()
            },
        );
        let mut ov_rt = SceneRuntime::default();
        // cpu=100 -> tint_stops evaluates at 100% -> pure red
        let ov_out = ov_rt.render_scene(&loaded_fan, Some(&ov), Some(&make_snap(100.0, 50.0, 50.0)), 0);
        let op = ov_out.image.get_pixel(0, 0);
        assert!(op[0] >= 200 && op[1] <= 10 && op[2] <= 10 && op[3] == 255, "unexpected ov red: {op:?}");

        // Verify SceneLayerOverride::default() skips serializing all None fields,
        // "__none__" unbinds a layer metric, and fps_range overrides LayerPlaybackMode::Speed.
        let empty_json = serde_json::to_string(&SceneLayerOverride::default()).unwrap();
        assert_eq!(empty_json, "{}");

        let mut fps_ov = ScenePackOverride::default();
        fps_ov.layer_overrides.insert(
            "pinwheel".into(),
            SceneLayerOverride {
                metric: Some(Some("__none__".into())),
                fps_range: Some([1.0, 10.0]),
                ..Default::default()
            },
        );
        // Unbound -> ratio 0 -> lo = 1.0 fps (1000ms/frame); dt=500ms stays on frame 0
        let mut fps_rt = SceneRuntime::default();
        let f0 = fps_rt.render_scene(&loaded_fan, Some(&fps_ov), Some(&make_snap(100.0, 50.0, 50.0)), 500);
        assert_eq!(f0.image.get_pixel(0, 0), [10, 200, 250, 255]);

        // Bind to cpu=100 -> ratio 1 -> hi = 10.0 fps (100ms/frame); dt=120ms advances into frame 1
        fps_ov.layer_overrides.get_mut("pinwheel").unwrap().metric = Some(Some("cpu.usage".into()));
        let mut fps_rt2 = SceneRuntime::default();
        let f1 = fps_rt2.render_scene(&loaded_fan, Some(&fps_ov), Some(&make_snap(100.0, 50.0, 50.0)), 120);
        assert_eq!(f1.image.get_pixel(0, 0), [250, 180, 20, 255]);
    }

    #[test]
    fn independent_tint_layers_and_upgrade_work() {
        let mut def = SceneDef {
            width: 32,
            height: 32,
            layers: vec![
                SceneLayerDef {
                    id: "hero".into(),
                    name: "Hero".into(),
                    kind: SceneLayerKind::Sprite,
                    target_layer_id: None,
                    animation: None,
                    enabled: true,
                    x: 0,
                    y: 0,
                    scale: 1.0,
                    z_index: 0,
                    opacity: 1.0,
                    frames: vec![FrameDef::Simple("h.png".into())],
                    metric: Some("cpu.usage".into()),
                    playback: LayerPlaybackMode::Loop,
                    speed_range: [1.0, 1.0],
                fps_range: None,
                    level_range: [0.0, 100.0],
                    visible_gte: None,
                    visible_lte: None,
                    only_when_composite: false,
                    tint_metric: Some("temp.cpu".into()),
                    tint_palette: TintPalette::Custom,
                    tint_range: [40.0, 90.0],
                    tint_stops: vec![
                        TintStopDef {
                            value: 40.0,
                            color: "#00ff00".into(),
                            strength: 0.0,
                        },
                        TintStopDef {
                            value: 90.0,
                            color: "#ff0000".into(),
                            strength: 1.0,
                        },
                    ],
                    stages: vec![],
                    opacity_metric: None,
                    opacity_metric_range: [0.0, 100.0],
                    opacity_output_range: [0.2, 1.0],
                },
                SceneLayerDef {
                    id: "glass".into(),
                    name: "Glass".into(),
                    kind: SceneLayerKind::Sprite,
                    target_layer_id: None,
                    animation: None,
                    enabled: true,
                    x: 8,
                    y: 0,
                    scale: 1.0,
                    z_index: 2,
                    opacity: 1.0,
                    frames: vec![FrameDef::Simple("g.png".into())],
                    metric: None,
                    playback: LayerPlaybackMode::Loop,
                    speed_range: [1.0, 1.0],
                fps_range: None,
                    level_range: [0.0, 100.0],
                    visible_gte: None,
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
            ],
            composite_rules: vec![],
        };

        // Upgrade embedded tint on `hero` -> extracts `hero_tint` targeting `hero`
        upgrade_embedded_layer_tints(&mut def);
        assert!(validate_scene_def(&def).is_ok());
        assert_eq!(def.layers.len(), 3);
        assert_eq!(def.layers[0].id, "hero");
        assert_eq!(def.layers[0].tint_palette, TintPalette::None);
        assert_eq!(def.layers[1].id, "hero_tint");
        assert_eq!(def.layers[1].kind, SceneLayerKind::Tint);
        assert_eq!(def.layers[1].target_layer_id.as_deref(), Some("hero"));
        assert_eq!(def.layers[1].metric.as_deref(), Some("temp.cpu"));
        assert!(def.layers[1].frames.is_empty());

        let mut layer_frames = HashMap::new();
        layer_frames.insert("hero".into(), vec![(solid_img(4, 4, [100, 120, 140, 255]), 200)]);
        layer_frames.insert("glass".into(), vec![(solid_img(4, 4, [120, 180, 220, 255]), 200)]);
        let loaded = LoadedScene::new(def.clone(), layer_frames.clone());
        let mut rt = SceneRuntime::default();
        // temp_cpu = 90 -> hero becomes pure red, glass stays untouched
        let out = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 50.0, 90.0)), 0);
        let p0 = out.image.get_pixel(0, 0);
        assert!(p0[0] >= 200 && p0[1] <= 10 && p0[2] <= 10 && p0[3] == 255, "unexpected hero red: {p0:?}");
        assert_eq!(out.image.get_pixel(8, 0), [120, 180, 220, 255]);

        // Cross-metric override on `hero_tint` (temp.cpu -> cpu.usage) + global tint targeting __all__
        let mut def_global = def;
        def_global.layers.push(SceneLayerDef {
            id: "global_tint".into(),
            name: "Global Tint".into(),
            kind: SceneLayerKind::Tint,
            target_layer_id: Some("__all__".into()),
            animation: None,
            enabled: true,
            x: 0,
            y: 0,
            scale: 1.0,
            z_index: 1,
            opacity: 1.0,
            frames: vec![],
            metric: Some("mem.usage".into()),
            playback: LayerPlaybackMode::Loop,
            speed_range: [1.0, 1.0],
            fps_range: None,
            level_range: [0.0, 100.0],
            visible_gte: None,
            visible_lte: None,
            only_when_composite: false,
            tint_metric: None,
            tint_palette: TintPalette::Custom,
            tint_range: [0.0, 100.0],
            tint_stops: vec![
                TintStopDef {
                    value: 0.0,
                    color: "#0000ff".into(),
                    strength: 0.0,
                },
                TintStopDef {
                    value: 100.0,
                    color: "#00ff00".into(),
                    strength: 1.0,
                },
            ],
            stages: vec![],
            opacity_metric: None,
            opacity_metric_range: [0.0, 100.0],
            opacity_output_range: [0.2, 1.0],
        });
        assert!(validate_scene_def(&def_global).is_ok());
        let loaded_global = LoadedScene::new(def_global, layer_frames);
        let mut rt2 = SceneRuntime::default();
        // z_index order: hero(0) -> global_tint(1) tints hero to green -> glass(2) drawn later stays [120, 180, 220, 255]
        let out2 = rt2.render_scene(&loaded_global, None, Some(&make_snap(20.0, 100.0, 40.0)), 0);
        let p2 = out2.image.get_pixel(0, 0);
        assert!(p2[1] >= 200 && p2[0] <= 10 && p2[2] <= 10 && p2[3] == 255, "unexpected global green: {p2:?}");
        assert_eq!(out2.image.get_pixel(8, 0), [120, 180, 220, 255]);
    }

    #[test]
    fn unified_linear_pct_range_and_custom_stages_work() {
        let mut def = SceneDef {
            width: 16,
            height: 16,
            layers: vec![
                SceneLayerDef {
                    id: "spinner".into(),
                    name: "Spinner".into(),
                    kind: SceneLayerKind::Sprite,
                    target_layer_id: None,
                    animation: None,
                    enabled: true,
                    x: 0,
                    y: 0,
                    scale: 1.0,
                    z_index: 0,
                    opacity: 1.0,
                    frames: vec![FrameDef::Simple("s0.png".into()), FrameDef::Simple("s1.png".into())],
                    metric: Some("cpu.usage".into()),
                    playback: LayerPlaybackMode::Speed,
                    speed_range: [1.0, 3.0],
                    fps_range: Some([1.0, 9.0]),
                    level_range: [0.0, 100.0],
                    visible_gte: None,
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
                    id: "staged".into(),
                    name: "Staged".into(),
                    kind: SceneLayerKind::Sprite,
                    target_layer_id: None,
                    animation: None,
                    enabled: true,
                    x: 4,
                    y: 0,
                    scale: 1.0,
                    z_index: 1,
                    opacity: 1.0,
                    frames: vec![
                        FrameDef::Simple("a0.png".into()),
                        FrameDef::Simple("m0.png".into()),
                        FrameDef::Simple("b0.png".into()),
                        FrameDef::Simple("b1.png".into()),
                    ],
                    metric: Some("mem.usage".into()),
                    playback: LayerPlaybackMode::StageAnim,
                    speed_range: [1.0, 1.0],
                    fps_range: None,
                    level_range: [0.0, 100.0],
                    visible_gte: None,
                    visible_lte: None,
                    only_when_composite: false,
                    tint_metric: None,
                    tint_palette: TintPalette::None,
                    tint_range: [0.0, 100.0],
                    tint_stops: vec![],
                    stages: vec![
                        LayerStageDef { name: "低".into(), min_value: 0.0, frame_start: 0, frame_count: 1, fps: Some(2.0) },
                        LayerStageDef { name: "中".into(), min_value: 50.0, frame_start: 1, frame_count: 1, fps: Some(4.0) },
                        LayerStageDef { name: "高".into(), min_value: 80.0, frame_start: 2, frame_count: 2, fps: Some(10.0) },
                    ],
                    opacity_metric: None,
                    opacity_metric_range: [0.0, 100.0],
                    opacity_output_range: [0.2, 1.0],
                },
                SceneLayerDef {
                    id: "meter".into(),
                    name: "Meter".into(),
                    kind: SceneLayerKind::Sprite,
                    target_layer_id: None,
                    animation: None,
                    enabled: true,
                    x: 8,
                    y: 0,
                    scale: 1.0,
                    z_index: 2,
                    opacity: 1.0,
                    frames: vec![
                        FrameDef::Simple("m0.png".into()),
                        FrameDef::Simple("m1.png".into()),
                        FrameDef::Simple("m2.png".into()),
                    ],
                    metric: Some("mem.usage".into()),
                    playback: LayerPlaybackMode::LevelFrame,
                    speed_range: [1.0, 1.0],
                    fps_range: None,
                    level_range: [0.0, 100.0],
                    visible_gte: None,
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
            ],
            composite_rules: vec![],
        };
        def.layers[0].metric = Some("cpu.usage".into());
        let mut layer_frames = HashMap::new();
        layer_frames.insert("spinner".into(), vec![
            (solid_img(2, 2, [10, 10, 10, 255]), 200),
            (solid_img(2, 2, [250, 250, 250, 255]), 200),
        ]);
        layer_frames.insert("staged".into(), vec![
            (solid_img(2, 2, [20, 40, 60, 255]), 200),
            (solid_img(2, 2, [0, 200, 120, 255]), 200),
            (solid_img(2, 2, [100, 200, 100, 255]), 200),
            (solid_img(2, 2, [200, 50, 50, 255]), 200),
        ]);
        layer_frames.insert("meter".into(), vec![
            (solid_img(2, 2, [0, 0, 100, 255]), 200),
            (solid_img(2, 2, [0, 255, 0, 255]), 200),
            (solid_img(2, 2, [255, 0, 0, 255]), 200),
        ]);
        let loaded = LoadedScene::new(def, layer_frames);

        let mut ov = ScenePackOverride::default();
        ov.layer_overrides.insert("spinner".into(), SceneLayerOverride {
            linear_pct_range: Some([20.0, 60.0]),
            ..Default::default()
        });
        ov.layer_overrides.insert("staged".into(), SceneLayerOverride {
            linear_pct_range: Some([20.0, 60.0]),
            ..Default::default()
        });
        ov.layer_overrides.insert("meter".into(), SceneLayerOverride {
            linear_pct_range: Some([20.0, 60.0]),
            ..Default::default()
        });

        let mut rt = SceneRuntime::default();
        // cpu=60 -> lin_ratio=1.0 -> 9.0 fps (~111ms/frame) -> frame 1 [250,250,250]
        // mem=40 -> lin_ratio=0.5 -> staged middle stage [0,200,120], meter frame 1 [0,255,0]
        let out_mid = rt.render_scene(&loaded, Some(&ov), Some(&make_snap(60.0, 40.0, 40.0)), 120);
        assert_eq!(out_mid.image.get_pixel(0, 0), [250, 250, 250, 255]);
        assert_eq!(out_mid.image.get_pixel(4, 0), [0, 200, 120, 255]);
        assert_eq!(out_mid.image.get_pixel(8, 0), [0, 255, 0, 255]);

        // Switch staged to manual custom_stages mapping using Studio's stage fps (10 fps on stage 2)
        ov.layer_overrides.insert("staged".into(), SceneLayerOverride {
            custom_stages: Some(vec![
                SceneStageOverrideDef { min_value: 0.0, stage_index: 0 },
                SceneStageOverrideDef { min_value: 40.0, stage_index: 2 },
            ]),
            ..Default::default()
        });
        let mut rt2 = SceneRuntime::default();
        let out_manual = rt2.render_scene(&loaded, Some(&ov), Some(&make_snap(60.0, 60.0, 40.0)), 120);
        assert_eq!(out_manual.image.get_pixel(4, 0), [200, 50, 50, 255]);
        assert_eq!(out_manual.image.get_pixel(8, 0), [255, 0, 0, 255]);

        // Manual speed_stops & LevelFrame custom_stages support
        let spd_stops = vec![
            SpeedStopDef { value: 0.0, speed_pct: 0.0 },
            SpeedStopDef { value: 50.0, speed_pct: 100.0 },
            SpeedStopDef { value: 100.0, speed_pct: 100.0 },
        ];
        assert!((eval_speed_stops(&spd_stops, 25.0) - 0.5).abs() < 1e-4);
        assert!((eval_speed_stops(&spd_stops, 50.0) - 1.0).abs() < 1e-4);

        ov.layer_overrides.insert("spinner".into(), SceneLayerOverride {
            speed_stops: Some(spd_stops),
            ..Default::default()
        });
        ov.layer_overrides.insert("meter".into(), SceneLayerOverride {
            custom_stages: Some(vec![
                SceneStageOverrideDef { min_value: 0.0, stage_index: 2 },
                SceneStageOverrideDef { min_value: 50.0, stage_index: 0 },
            ]),
            ..Default::default()
        });
        let mut rt3 = SceneRuntime::default();
        // cpu=50 -> speed_stops picks 100% speed (9.0 fps -> 111ms/frame -> frame 1 at 120ms)
        // mem=40 -> meter custom_stages picks frame 2 [255,0,0]
        let out_stops = rt3.render_scene(&loaded, Some(&ov), Some(&make_snap(50.0, 40.0, 40.0)), 120);
        assert_eq!(out_stops.image.get_pixel(0, 0), [250, 250, 250, 255]);
        assert_eq!(out_stops.image.get_pixel(8, 0), [255, 0, 0, 255]);

        // Linear start/end stage endpoints (including subset and reversed endpoints) & inverse pct range
        ov.layer_overrides.insert("staged".into(), SceneLayerOverride {
            linear_pct_range: Some([20.0, 80.0]),
            linear_stage_range: Some([2, 0]),
            ..Default::default()
        });
        ov.layer_overrides.insert("meter".into(), SceneLayerOverride {
            linear_pct_range: Some([80.0, 20.0]),
            linear_stage_range: Some([0, 2]),
            ..Default::default()
        });
        let mut rt4 = SceneRuntime::default();
        // mem=20 -> staged r_lin=0.0 -> stage 2 ([200,50,50]); meter r_lin=1.0 -> frame 2 ([255,0,0])
        let out_bounds = rt4.render_scene(&loaded, Some(&ov), Some(&make_snap(50.0, 20.0, 40.0)), 120);
        assert_eq!(out_bounds.image.get_pixel(4, 0), [200, 50, 50, 255]);
        assert_eq!(out_bounds.image.get_pixel(8, 0), [255, 0, 0, 255]);
    }

    #[test]
    fn scene_tint_step_mode_uses_hard_thresholds() {
        let img = solid_img(2, 2, [52, 224, 214, 255]);
        let stops = vec![
            TintStopDef { value: 0.0, color: "#36d7cf".into(), strength: 0.0 },
            TintStopDef { value: 10.0, color: "#ffbe26".into(), strength: 0.55 },
            TintStopDef { value: 100.0, color: "#ff4430".into(), strength: 0.85 },
        ];
        let at10 = apply_custom_tint_stops_with_mode(&img, &stops, 10.0, TintCurveMode::Step);
        let at34 = apply_custom_tint_stops_with_mode(&img, &stops, 34.0, TintCurveMode::Step);
        let at99 = apply_custom_tint_stops_with_mode(&img, &stops, 99.0, TintCurveMode::Step);
        assert_eq!(at34.get_pixel(0, 0), at10.get_pixel(0, 0));
        assert_eq!(at99.get_pixel(0, 0), at10.get_pixel(0, 0));
        let p = at34.get_pixel(0, 0);
        assert!(p[0] > p[1] && p[1] > p[2], "expected yellow at 34% in step mode, got {p:?}");
    }
    fn unavailable_scene(playback: &str) -> LoadedScene {
        let def: SceneDef = serde_json::from_str(&format!(
            r#"{{"width":32,"height":32,"layers":[{{"id":"fan","name":"fan","frames":[],
            "metric":"fan.cpu","fallback":"mem.usage","playback":"{playback}",
            "speed_range":[1.0,1.0],"level_range":[0,4000]}}]}}"#
        ))
        .expect("scene with legacy fallback field still parses");
        let mut frames = HashMap::new();
        frames.insert(
            "fan".to_string(),
            vec![
                (solid_img(4, 4, [10, 200, 250, 255]), 200),
                (solid_img(4, 4, [250, 180, 20, 255]), 200),
            ],
        );
        LoadedScene::new(def, frames)
    }

    #[test]
    fn unavailable_metric_hides_layer_by_default_and_ignores_legacy_fallback() {
        let loaded = unavailable_scene("loop");
        let mut rt = SceneRuntime::default();
        // fan.cpu unavailable; mem.usage (the legacy fallback) is available but must not be used.
        let out = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 50.0, 50.0)), 250);
        assert_eq!(out.image.get_pixel(0, 0)[3], 0);
    }

    #[test]
    fn unavailable_metric_static_freezes_animation_on_first_frame() {
        let loaded = unavailable_scene("loop");
        let mut rt = SceneRuntime::default();
        rt.set_policy(UnavailablePolicy::Static);
        let snap = make_snap(20.0, 50.0, 50.0);
        let a = rt.render_scene(&loaded, None, Some(&snap), 0);
        let b = rt.render_scene(&loaded, None, Some(&snap), 250);
        assert_eq!(a.image.get_pixel(0, 0), [10, 200, 250, 255]);
        assert_eq!(b.image.get_pixel(0, 0), [10, 200, 250, 255]);
    }

    #[test]
    fn unavailable_metric_static_does_not_draw_level_gauge_layers() {
        let loaded = unavailable_scene("level_frame");
        let mut rt = SceneRuntime::default();
        rt.set_policy(UnavailablePolicy::Static);
        let out = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 50.0, 50.0)), 0);
        assert_eq!(out.image.get_pixel(0, 0)[3], 0);
    }

    // ---- tray layers share clocks with desktop layers ---------------------------------------

    fn anim_scene() -> LoadedScene {
        let def: SceneDef = serde_json::from_str(
            r#"{"width":32,"height":32,"layers":[
              {"id":"hero","name":"hero","animation":"spin","frames":[],"metric":"cpu.usage",
               "playback":"speed","fps_range":[2.8,10.0]},
              {"id":"hero_mem","name":"hero mem","animation":"spin","frames":[],"metric":"mem.usage",
               "playback":"speed","fps_range":[2.8,10.0]}
            ]}"#,
        )
        .unwrap();
        let mut frames = HashMap::new();
        let mk = |n: u8| (solid_img(4, 4, [n * 10, 100, 200, 255]), 160u32);
        frames.insert("hero".to_string(), (0..12).map(mk).collect::<Vec<_>>());
        frames.insert("hero_mem".to_string(), (0..12).map(mk).collect::<Vec<_>>());
        LoadedScene::new(def, frames)
    }

    fn tray_with(metrics: &[(&str, &str)]) -> crate::tray_scene::LoadedTray {
        use crate::tray_scene::{ComposerLayerInput, LoadedTray, TrayComposer, TrayLayerDef};
        let anim: AnimationDef = serde_json::from_str(
            r#"{"name":"spin","playback":"speed","fps_range":[2.8,10.0],"frames":["f.png"]}"#,
        )
        .unwrap();
        let img = solid_img(4, 4, [9, 9, 9, 255]);
        let mut layers = Vec::new();
        let mut frames = HashMap::new();
        for (i, (id, metric)) in metrics.iter().enumerate() {
            let def = TrayLayerDef {
                id: id.to_string(),
                name: String::new(),
                animation: "spin".into(),
                metric: Some(metric.to_string()),
                x: 0,
                y: 0,
                scale: 1.0,
                z_index: i as i32,
                opacity: 1.0,
                enabled: true,
                visible_gte: None,
                visible_lte: None,
            };
            let mut layer = def.to_layer(&anim);
            layer.frames = vec![];
            frames.insert(layer.id.clone(), (0..12).map(|n| (solid_img(4, 4, [n * 10, 1, 1, 255]), 160u32)).collect());
            layers.push(layer);
        }
        let inputs: Vec<ComposerLayerInput> = (0..layers.len())
            .map(|_| ComposerLayerInput { anim_key: "spin", x: 0, y: 0, scale: 1.0, opacity: 1.0, frames: vec![vec![&img]] })
            .collect();
        let composer = TrayComposer::build(&inputs, 16, &mut crate::frame_sizes::SizedFrameCache::default());
        LoadedTray { layers, frames, composer }
    }

    #[test]
    fn tray_and_desktop_layers_with_same_animation_and_metric_show_the_same_frame() {
        let scene = anim_scene();
        let tray = tray_with(&[("star", "cpu.usage"), ("other", "mem.usage")]);
        for (cpu, mem, step) in [(0.0, 90.0, 100.0), (60.0, 10.0, 100.0), (100.0, 30.0, 37.0), (80.0, 80.0, 250.0)] {
            let snap = make_snap(cpu, mem, 50.0);
            let mut rt = SceneRuntime::default();
            for n in 0..100 {
                rt.advance_clock(step);
                // Alternate evaluation order: the result must not depend on who goes first.
                let (picks, pet) = if n % 2 == 0 {
                    let t = rt.tray_layer_frames(&tray, None, Some(&snap));
                    (t, rt.render_scene(&scene, None, Some(&snap), 0))
                } else {
                    let p = rt.render_scene(&scene, None, Some(&snap), 0);
                    (rt.tray_layer_frames(&tray, None, Some(&snap)), p)
                };
                assert_eq!(picks[0], pet.layer_frame_indices.get("hero").copied(), "cpu layer, step {n}");
                assert_eq!(picks[1], pet.layer_frame_indices.get("hero_mem").copied(), "mem layer, step {n}");
            }
        }
    }

    #[test]
    fn different_metric_gives_an_independent_clock() {
        let tray = tray_with(&[("a", "cpu.usage"), ("b", "mem.usage")]);
        let snap = make_snap(100.0, 0.0, 50.0);
        let mut rt = SceneRuntime::default();
        let mut diverged = false;
        for _ in 0..30 {
            rt.advance_clock(100.0);
            let p = rt.tray_layer_frames(&tray, None, Some(&snap));
            diverged |= p[0] != p[1];
        }
        assert!(diverged, "10 fps vs 2.8 fps layers must drift apart");
    }

    #[test]
    fn tray_clock_runs_without_the_desktop_sprite() {
        let scene = anim_scene();
        let tray = tray_with(&[("star", "cpu.usage")]);
        let snap = make_snap(100.0, 0.0, 50.0);
        let mut tray_only = SceneRuntime::default();
        let mut full = SceneRuntime::default();
        for _ in 0..40 {
            tray_only.advance_clock(100.0);
            let t = tray_only.tray_layer_frames(&tray, None, Some(&snap));
            let f = full.render_scene(&scene, None, Some(&snap), 100);
            assert_eq!(t[0], f.layer_frame_indices.get("hero").copied());
        }
        // 4 s at 10 fps over 12 frames.
        assert_eq!(tray_only.tray_layer_frames(&tray, None, Some(&snap))[0], Some(40 % 12));
    }

    #[test]
    fn tray_layer_follows_unavailable_policy_enabled_flag_and_first_snapshot() {
        let tray = tray_with(&[("star", "cpu.usage")]);
        let mut rt = SceneRuntime::default();
        assert_eq!(rt.tray_layer_frames(&tray, None, None), vec![Some(0)]);

        let mut snap = make_snap(50.0, 40.0, 50.0);
        snap.metrics.get_mut("cpu.usage").unwrap().available = false;
        rt.advance_clock(300.0);
        assert_eq!(rt.tray_layer_frames(&tray, None, Some(&snap)), vec![None]);
        rt.set_policy(UnavailablePolicy::Static);
        rt.advance_clock(300.0);
        assert_eq!(rt.tray_layer_frames(&tray, None, Some(&snap)), vec![Some(0)]);

        let mut ov = ScenePackOverride::default();
        ov.layer_overrides.insert("tray:star".into(), SceneLayerOverride { enabled: Some(false), ..Default::default() });
        let ok = make_snap(50.0, 40.0, 50.0);
        assert_eq!(rt.tray_layer_frames(&tray, Some(&ov), Some(&ok)), vec![None]);
    }

    #[test]
    fn tray_layer_metric_override_rebinds_the_layer() {
        let tray = tray_with(&[("star", "cpu.usage")]);
        let snap = make_snap(100.0, 0.0, 50.0);
        let mut ov = ScenePackOverride::default();
        ov.layer_overrides.insert(
            "tray:star".into(),
            SceneLayerOverride { metric: Some(Some("mem.usage".into())), ..Default::default() },
        );
        let (mut a, mut b) = (SceneRuntime::default(), SceneRuntime::default());
        a.advance_clock(1000.0);
        b.advance_clock(1000.0);
        let fast = a.tray_layer_frames(&tray, None, Some(&snap))[0];
        let slow = b.tray_layer_frames(&tray, Some(&ov), Some(&snap))[0];
        assert_ne!(fast, slow, "cpu 100% (10 fps) vs mem 0% (2.8 fps) after 1 s");
    }
}
