use crate::bindings::BindingProfile;
use crate::scene::{validate_scene_def, AnimationDef, SceneDef, SceneLayerKind};
use crate::tray_scene::TrayLayerDef;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum FrameDef {
    Detailed {
        file: String,
        #[serde(default = "default_frame_ms")]
        ms: u32,
        /// Optional size variants: pixel size -> file name (`file` stays the base image).
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        sizes: BTreeMap<String, String>,
    },
    Simple(String),
}

fn default_frame_ms() -> u32 {
    500
}

impl FrameDef {
    pub fn file(&self) -> &str {
        match self {
            FrameDef::Detailed { file, .. } => file.as_str(),
            FrameDef::Simple(s) => s.as_str(),
        }
    }

    /// Size variants as (pixel size, file name), sorted by size. Invalid keys are ignored.
    pub fn size_variants(&self) -> Vec<(u32, &str)> {
        match self {
            FrameDef::Detailed { sizes, .. } => {
                let mut v: Vec<(u32, &str)> = sizes
                    .iter()
                    .filter_map(|(k, f)| {
                        k.trim()
                            .parse::<u32>()
                            .ok()
                            .filter(|n| *n > 0)
                            .map(|n| (n, f.as_str()))
                    })
                    .collect();
                v.sort_by_key(|(n, _)| *n);
                v
            }
            FrameDef::Simple(_) => Vec::new(),
        }
    }

    pub fn duration_ms(&self) -> u32 {
        match self {
            FrameDef::Detailed { ms, .. } => (*ms).clamp(80, 10_000),
            FrameDef::Simple(_) => 500,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PackCapabilities {
    #[serde(default = "default_true")]
    pub has_tray: bool,
    #[serde(default)]
    pub has_pet: bool,
    #[serde(default)]
    pub pet_mode: Option<String>,
}

fn default_true() -> bool {
    true
}

impl Default for PackCapabilities {
    fn default() -> Self {
        Self {
            has_tray: true,
            has_pet: false,
            pet_mode: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct TraySection {
    /// Pixel sizes the pack was authored for (informational; frames are scaled to the tray size).
    #[serde(default)]
    pub sizes: Vec<u32>,
    #[serde(default)]
    pub macos_template: bool,
    /// Layers composited into the tray icon. Empty = the tray shows the app's own icon.
    #[serde(default)]
    pub layers: Vec<TrayLayerDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PackManifestV2 {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    #[serde(default = "default_author")]
    pub author: String,
    #[serde(default)]
    pub capabilities: PackCapabilities,
    #[serde(default)]
    pub tray: TraySection,
    #[serde(default)]
    pub pet: Option<serde_json::Value>,
    #[serde(default)]
    pub scene: Option<SceneDef>,
    /// Pack animation library, shared by desktop sprite layers and tray layers.
    #[serde(default)]
    pub animations: BTreeMap<String, AnimationDef>,
    #[serde(default)]
    pub default_bindings: Option<BindingProfile>,
}

fn default_author() -> String {
    "Unknown".to_string()
}

pub fn validate_safe_filename(name: &str) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains(':')
    {
        return Err(format!("unsafe frame filename: '{name}'"));
    }
    Ok(())
}

fn validate_safe_dir(dir: &str) -> Result<(), String> {
    let d = dir.trim();
    if d.is_empty() || d.starts_with('/') || d.contains("..") || d.contains('\\') || d.contains(':') {
        return Err(format!("unsafe animation folder: '{dir}'"));
    }
    Ok(())
}

pub fn parse_manifest_json(raw_json: &str) -> Result<PackManifestV2, String> {
    if raw_json.trim().is_empty() {
        return Err("manifest.json is empty".to_string());
    }
    let mut manifest: PackManifestV2 =
        serde_json::from_str(raw_json).map_err(|e| format!("invalid manifest JSON: {e}"))?;
    manifest.id = manifest.id.trim().to_string();
    manifest.name = manifest.name.trim().to_string();
    if manifest.id.is_empty() || manifest.name.is_empty() {
        return Err("manifest 'id' and 'name' must be non-empty".to_string());
    }
    if manifest.schema_version != 2 {
        return Err(format!(
            "unsupported schema_version {} (this version only loads schema 2 packs with an 'animations' library)",
            manifest.schema_version
        ));
    }

    for (id, anim) in &manifest.animations {
        validate_safe_filename(id)?;
        if anim.frames.is_empty() {
            return Err(format!("animation '{id}' has no frames"));
        }
        if let Some(dir) = &anim.dir {
            validate_safe_dir(dir)?;
        }
        for f in &anim.frames {
            validate_safe_filename(f.file())?;
            for (_, name) in f.size_variants() {
                validate_safe_filename(name)?;
            }
        }
    }

    if let Some(scene) = manifest.scene.as_mut() {
        for layer in scene.layers.iter_mut() {
            if layer.kind != SceneLayerKind::Sprite {
                continue;
            }
            let Some(anim_id) = layer.animation.clone() else {
                return Err(format!(
                    "scene layer '{}' must reference an animation (\"animation\": \"<id>\"); this pack uses an unsupported older format",
                    layer.id
                ));
            };
            let anim = manifest.animations.get(&anim_id).ok_or_else(|| {
                format!("scene layer '{}' references unknown animation '{anim_id}'", layer.id)
            })?;
            anim.apply_to_layer(layer);
        }
        validate_scene_def(scene)?;
    }

    let mut tray_ids = std::collections::HashSet::new();
    for l in &manifest.tray.layers {
        validate_safe_filename(&l.id)?;
        if !tray_ids.insert(l.id.clone()) {
            return Err(format!("duplicate tray layer id '{}'", l.id));
        }
        if !manifest.animations.contains_key(&l.animation) {
            return Err(format!(
                "tray layer '{}' references unknown animation '{}'",
                l.id, l.animation
            ));
        }
    }

    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW_PACK: &str = r#"{
      "schema_version": 2, "id": "p", "name": "P",
      "animations": {
        "spin": { "name": "Spin", "dir": "scene/layers/hero", "playback": "speed", "fps_range": [2.0, 8.0],
                  "frames": [{ "file": "a.png", "ms": 100, "sizes": {"16": "a16.png"} }, "b.png"] }
      },
      "scene": { "width": 64, "height": 64, "layers": [
        { "id": "hero", "name": "Hero", "animation": "spin", "metric": "cpu.usage", "x": 4, "y": 4 } ] },
      "tray": { "layers": [ { "id": "star", "animation": "spin", "metric": "cpu.usage" } ] }
    }"#;

    #[test]
    fn parses_animation_pack_and_copies_animation_into_scene_layers() {
        let m = parse_manifest_json(NEW_PACK).expect("new format parses");
        let hero = &m.scene.as_ref().unwrap().layers[0];
        assert_eq!(hero.frames.len(), 2);
        assert_eq!(hero.fps_range, Some([2.0, 8.0]));
        assert_eq!(m.animations["spin"].frames[0].size_variants(), vec![(16, "a16.png")]);
        assert_eq!(m.tray.layers[0].animation, "spin");
    }

    #[test]
    fn pack_without_tray_layers_or_scene_is_valid() {
        let m = parse_manifest_json(r#"{"schema_version":2,"id":"x","name":"X"}"#).unwrap();
        assert!(m.tray.layers.is_empty());
        assert!(m.scene.is_none());
    }

    #[test]
    fn rejects_old_format_packs_with_a_clear_error() {
        let v1 = r#"{"schema_version":1,"id":"x","name":"X","sizes":[16],"states":{}}"#;
        assert!(parse_manifest_json(v1).unwrap_err().contains("unsupported schema_version"));
        let inline = r#"{"schema_version":2,"id":"x","name":"X",
          "scene":{"width":64,"height":64,"layers":[{"id":"a","name":"a","frames":["f.png"]}]}}"#;
        assert!(parse_manifest_json(inline).unwrap_err().contains("must reference an animation"));
    }

    #[test]
    fn rejects_unknown_animation_references_and_unsafe_names() {
        let bad_tray = NEW_PACK.replace(r#""animation": "spin", "metric": "cpu.usage" } ] }"#, r#""animation": "nope" } ] }"#);
        assert!(parse_manifest_json(&bad_tray).unwrap_err().contains("unknown animation"));
        let evil = NEW_PACK.replace("a16.png", "../evil.png");
        assert!(parse_manifest_json(&evil).unwrap_err().contains("unsafe frame filename"));
        let evil_dir = NEW_PACK.replace("scene/layers/hero", "../hero");
        assert!(parse_manifest_json(&evil_dir).unwrap_err().contains("unsafe animation folder"));
    }
}
