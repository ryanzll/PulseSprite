use super::tint::parse_hex_rgb;
use crate::compositor::RgbaImage;
use crate::manifest::{validate_safe_filename, FrameDef};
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

