use crate::bindings::{preset_daily_balanced, BindingProfile, PropDriver};
use crate::scene::{validate_scene_def, SceneDef};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum FrameDef {
    Detailed {
        file: String,
        #[serde(default = "default_frame_ms")]
        ms: u32,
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

    pub fn duration_ms(&self) -> u32 {
        match self {
            FrameDef::Detailed { ms, .. } => (*ms).clamp(80, 10_000),
            FrameDef::Simple(_) => 500,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StateDef {
    #[serde(default = "default_state_fps")]
    pub default_fps: Option<f64>,
    pub frames: Vec<FrameDef>,
}

fn default_state_fps() -> Option<f64> {
    None
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PropDef {
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub driver: PropDriver,
    #[serde(default)]
    pub frames: Vec<String>,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TraySection {
    pub sizes: Vec<u32>,
    #[serde(default)]
    pub macos_template: bool,
    pub states: BTreeMap<String, StateDef>,
    #[serde(default)]
    pub props: BTreeMap<String, PropDef>,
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
    pub tray: TraySection,
    #[serde(default)]
    pub pet: Option<serde_json::Value>,
    #[serde(default)]
    pub scene: Option<SceneDef>,
    #[serde(default)]
    pub default_bindings: Option<BindingProfile>,
}

fn default_author() -> String {
    "Unknown".to_string()
}

#[derive(Debug, Deserialize)]
struct RawManifestRoot {
    schema_version: u32,
    id: String,
    name: String,
    #[serde(default)]
    author: Option<String>,
    #[serde(default)]
    capabilities: Option<PackCapabilities>,
    // v2 shape
    #[serde(default)]
    tray: Option<TraySection>,
    #[serde(default)]
    pet: Option<serde_json::Value>,
    #[serde(default)]
    scene: Option<SceneDef>,
    #[serde(default)]
    default_bindings: Option<BindingProfile>,
    // v1 shape
    #[serde(default)]
    sizes: Option<Vec<u32>>,
    #[serde(default)]
    states: Option<BTreeMap<String, StateDef>>,
    #[serde(default)]
    props: Option<BTreeMap<String, PropDef>>,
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

fn upgrade_v1_states(v1_states: &BTreeMap<String, StateDef>) -> BTreeMap<String, StateDef> {
    let mut out = BTreeMap::new();

    for (k, v) in v1_states {
        let base_ms = v
            .default_fps
            .map(|fps| (1000.0 / fps.max(0.1)).round() as u32)
            .unwrap_or(500);

        let frames: Vec<FrameDef> = v
            .frames
            .iter()
            .map(|f| FrameDef::Detailed {
                file: f.file().to_string(),
                ms: base_ms,
            })
            .collect();

        out.insert(
            k.clone(),
            StateDef {
                default_fps: v.default_fps,
                frames: frames.clone(),
            },
        );

        match k.as_str() {
            "idle" => {
                let calm_frames = if frames.len() == 2 {
                    vec![
                        FrameDef::Detailed {
                            file: frames[0].file().to_string(),
                            ms: 1600,
                        },
                        FrameDef::Detailed {
                            file: frames[1].file().to_string(),
                            ms: 200,
                        },
                    ]
                } else {
                    frames
                };
                out.insert(
                    "calm".to_string(),
                    StateDef {
                        default_fps: v.default_fps,
                        frames: calm_frames,
                    },
                );
            }
            "busy" => {
                let act_frames: Vec<FrameDef> = v
                    .frames
                    .iter()
                    .map(|f| FrameDef::Detailed {
                        file: f.file().to_string(),
                        ms: 450,
                    })
                    .collect();
                let int_frames: Vec<FrameDef> = v
                    .frames
                    .iter()
                    .map(|f| FrameDef::Detailed {
                        file: f.file().to_string(),
                        ms: 250,
                    })
                    .collect();
                out.insert(
                    "active".to_string(),
                    StateDef {
                        default_fps: Some(2.2),
                        frames: act_frames,
                    },
                );
                out.insert(
                    "intense".to_string(),
                    StateDef {
                        default_fps: Some(4.0),
                        frames: int_frames,
                    },
                );
            }
            "hot" => {
                let hot_frames: Vec<FrameDef> = v
                    .frames
                    .iter()
                    .map(|f| FrameDef::Detailed {
                        file: f.file().to_string(),
                        ms: 350,
                    })
                    .collect();
                out.insert(
                    "hot".to_string(),
                    StateDef {
                        default_fps: v.default_fps,
                        frames: hot_frames,
                    },
                );
            }
            "fan" => {
                let fan_frames: Vec<FrameDef> = v
                    .frames
                    .iter()
                    .map(|f| FrameDef::Detailed {
                        file: f.file().to_string(),
                        ms: 300,
                    })
                    .collect();
                out.insert(
                    "fan".to_string(),
                    StateDef {
                        default_fps: v.default_fps,
                        frames: fan_frames,
                    },
                );
            }
            _ => {}
        }
    }

    out
}

fn upgrade_v1_props(v1_props: &BTreeMap<String, PropDef>) -> BTreeMap<String, PropDef> {
    let mut out = BTreeMap::new();
    for (k, v) in v1_props {
        let driver = match k.as_str() {
            "none" => PropDriver::None,
            "fan" | "windmill" => PropDriver::Rate,
            _ => PropDriver::Level,
        };
        let prop_def = PropDef {
            source: v.source.clone(),
            driver,
            frames: v.frames.clone(),
        };
        out.insert(k.clone(), prop_def.clone());
        match k.as_str() {
            "mem" => {
                out.entry("mem_bar".to_string()).or_insert(prop_def);
            }
            "fan" => {
                out.entry("windmill".to_string()).or_insert(prop_def);
            }
            "temp" => {
                out.entry("thermometer".to_string()).or_insert(prop_def);
            }
            _ => {}
        }
    }
    out
}

pub fn parse_manifest_json(raw_json: &str) -> Result<PackManifestV2, String> {
    if raw_json.trim().is_empty() {
        return Err("manifest.json is empty".to_string());
    }
    let root: RawManifestRoot =
        serde_json::from_str(raw_json).map_err(|e| format!("invalid manifest JSON: {e}"))?;

    let id = root.id.trim().to_string();
    let name = root.name.trim().to_string();
    if id.is_empty() || name.is_empty() {
        return Err("manifest 'id' and 'name' must be non-empty".to_string());
    }

    let manifest = match root.schema_version {
        2 => {
            let tray = root
                .tray
                .ok_or_else(|| "schema_version 2 manifest missing 'tray' object".to_string())?;
            PackManifestV2 {
                schema_version: 2,
                id,
                name,
                author: root.author.unwrap_or_else(default_author),
                capabilities: root.capabilities.unwrap_or_default(),
                tray,
                pet: root.pet,
                scene: root.scene,
                default_bindings: root.default_bindings,
            }
        }
        1 => {
            let sizes = root
                .sizes
                .ok_or_else(|| "schema_version 1 manifest missing 'sizes'".to_string())?;
            let raw_states = root
                .states
                .ok_or_else(|| "schema_version 1 manifest missing 'states'".to_string())?;
            let raw_props = root.props.unwrap_or_default();
            PackManifestV2 {
                schema_version: 1,
                id,
                name,
                author: root.author.unwrap_or_else(|| "PulseSprite v1".to_string()),
                capabilities: PackCapabilities {
                    has_tray: true,
                    has_pet: false,
                    pet_mode: None,
                },
                tray: TraySection {
                    sizes,
                    macos_template: false,
                    states: upgrade_v1_states(&raw_states),
                    props: upgrade_v1_props(&raw_props),
                },
                pet: None,
                scene: None,
                default_bindings: Some(preset_daily_balanced()),
            }
        }
        other => {
            return Err(format!("unsupported schema_version {other} (expected 1 or 2)"));
        }
    };

    if manifest.tray.sizes.is_empty() {
        return Err("tray.sizes must not be empty".to_string());
    }
    if manifest.tray.states.is_empty() {
        return Err("tray.states must not be empty".to_string());
    }

    for (st_name, st_def) in &manifest.tray.states {
        if st_def.frames.is_empty() {
            return Err(format!("tray.states.{st_name}.frames must not be empty"));
        }
        for f in &st_def.frames {
            validate_safe_filename(f.file())?;
        }
    }

    for (prop_name, prop_def) in &manifest.tray.props {
        let _ = prop_name;
        for f in &prop_def.frames {
            validate_safe_filename(f)?;
        }
    }

    if let Some(ref scene) = manifest.scene {
        validate_scene_def(scene)?;
    }

    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_v2_manifest_from_plan_spec() {
        let json = r#"{
          "schema_version": 2,
          "id": "sprite_default_v2",
          "name": "PulseSprite默认水滴 (v2)",
          "author": "PulseSprite Team",
          "capabilities": { "has_tray": true, "has_pet": false },
          "tray": {
            "sizes": [16, 24, 32],
            "macos_template": true,
            "states": {
              "calm": { "frames": [{ "file": "calm_01.png", "ms": 1600 }, { "file": "calm_02.png", "ms": 200 }] },
              "active": { "frames": [{ "file": "act_01.png", "ms": 450 }, { "file": "act_02.png", "ms": 450 }] }
            },
            "props": {
              "none": { "source": "builtin:none", "driver": "none" },
              "mem_bar": { "source": "builtin:mem_bar", "driver": "level" }
            }
          },
          "default_bindings": {
            "tray_mode": "AUTO_PARALLEL",
            "tray_bindings": {
              "body_anim": { "metric": "cpu.usage", "driver": "rate", "levels": [30, 70], "fps_range": [0.5, 4.0] },
              "mood_tint": { "metric": "temp.cpu", "fallback": "cpu.usage", "levels": [65, 80] },
              "held_prop": { "metric": "mem.usage", "prop": "mem_bar", "driver": "level", "levels": [50, 80, 92] }
            },
            "alerts": [
              { "id": "hot_alert", "metric": "temp.cpu", "gte": 80, "enter": 2, "exit": 5, "anim": "hot", "prop": "thermometer", "priority": 1 }
            ]
          }
        }"#;
        let parsed = parse_manifest_json(json).expect("v2 manifest should parse");
        assert_eq!(parsed.schema_version, 2);
        assert_eq!(parsed.tray.states["calm"].frames[0].duration_ms(), 1600);
        assert_eq!(parsed.tray.states["calm"].frames[1].duration_ms(), 200);
        assert!(parsed.default_bindings.is_some());
    }

    #[test]
    fn rejects_path_traversal_in_frame_names() {
        let json = r#"{
          "schema_version": 2,
          "id": "bad_pack",
          "name": "Bad Pack",
          "tray": {
            "sizes": [16],
            "states": { "calm": { "frames": ["../secret.png"] } },
            "props": {}
          }
        }"#;
        let err = parse_manifest_json(json).unwrap_err();
        assert!(err.contains("unsafe frame filename"));
    }

    #[test]
    fn upgrades_v1_manifest_with_calm_active_intense() {
        let raw = r#"{
          "schema_version": 1,
          "id": "legacy_v1",
          "name": "Legacy V1",
          "sizes": [16, 24, 32],
          "states": {
            "idle": {
              "frames": [
                { "file": "idle_01.png", "ms": 1600 },
                { "file": "idle_02.png", "ms": 200 }
              ]
            },
            "busy": { "frames": [{ "file": "busy_01.png", "ms": 400 }] }
          },
          "props": {
            "mem_bar": { "kind": "builtin", "driver": "level" }
          }
        }"#;
        let parsed = parse_manifest_json(raw).expect("v1 manifest parses and upgrades");
        assert_eq!(parsed.schema_version, 1);
        assert!(parsed.tray.states.contains_key("calm"));
        assert!(parsed.tray.states.contains_key("active"));
        assert!(parsed.tray.states.contains_key("intense"));
        assert_eq!(parsed.tray.states["calm"].frames[0].duration_ms(), 1600);
        assert_eq!(parsed.tray.states["calm"].frames[1].duration_ms(), 200);
        assert!(parsed.tray.props.contains_key("mem_bar"));
    }
}
