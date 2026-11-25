use crate::i18n::AppLanguage;
use pacespirit_core::{preset_daily_balanced, BindingProfile, ScenePackOverride};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

fn default_true() -> bool {
    true
}

fn default_pet_size() -> u32 {
    64
}

fn default_opacity() -> u8 {
    100
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FloatingPetConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_pet_size")]
    pub size_px: u32,
    #[serde(default = "default_true")]
    pub show_metrics: bool,
    #[serde(default)]
    pub click_through: bool,
    #[serde(default = "default_opacity")]
    pub opacity: u8,
    #[serde(default)]
    pub x: Option<i32>,
    #[serde(default)]
    pub y: Option<i32>,
}

impl Default for FloatingPetConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            size_px: 64,
            show_metrics: true,
            click_through: false,
            opacity: 100,
            x: None,
            y: None,
        }
    }
}

impl FloatingPetConfig {
    pub fn normalized(mut self) -> Self {
        self.size_px = match self.size_px {
            0..=55 => 48,
            56..=80 => 64,
            _ => 96,
        };
        self.opacity = self.opacity.clamp(35, 100);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub active_pack_id: Option<String>,
    #[serde(default)]
    pub active_pack_path: Option<String>,
    #[serde(default = "preset_daily_balanced")]
    pub binding_profile: BindingProfile,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub simulation_enabled: bool,
    #[serde(default)]
    pub pet: FloatingPetConfig,
    #[serde(default)]
    pub scene_overrides: BTreeMap<String, ScenePackOverride>,
    #[serde(default)]
    pub language: AppLanguage,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            active_pack_id: None,
            active_pack_path: None,
            binding_profile: preset_daily_balanced(),
            paused: false,
            simulation_enabled: false,
            pet: FloatingPetConfig::default(),
            scene_overrides: BTreeMap::new(),
            language: AppLanguage::ZhCn,
        }
    }
}

pub fn config_file_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("PaceSpirit").join("config.json"))
}

pub fn load_app_config() -> AppConfig {
    let Some(path) = config_file_path() else {
        return AppConfig::default();
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return AppConfig::default();
    };
    let mut cfg: AppConfig = serde_json::from_str(&raw).unwrap_or_default();
    cfg.pet = cfg.pet.normalized();
    cfg
}

pub fn save_app_config(cfg: &AppConfig) -> Result<(), String> {
    let Some(path) = config_file_path() else {
        return Err("config directory unavailable".to_string());
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create config dir failed: {e}"))?;
    }
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("serialize config failed: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("write config failed: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_config_without_pet_defaults_cleanly() {
        let legacy = r#"{"paused":true,"simulation_enabled":false}"#;
        let parsed: AppConfig = serde_json::from_str(legacy).unwrap();
        assert!(parsed.paused);
        assert!(parsed.pet.enabled);
        assert_eq!(parsed.pet.size_px, 64);
        assert!(parsed.pet.show_metrics);
        assert!(!parsed.pet.click_through);
        assert!(parsed.scene_overrides.is_empty());
        assert_eq!(parsed.language, AppLanguage::ZhCn);
    }

    #[test]
    fn config_language_round_trips_cleanly() {
        let mut cfg = AppConfig::default();
        cfg.language = AppLanguage::EnUs;
        let json = serde_json::to_string(&cfg).unwrap();
        let parsed: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.language, AppLanguage::EnUs);
    }

    #[test]
    fn pet_config_normalizes_sizes_and_opacity() {
        let cfg = FloatingPetConfig {
            size_px: 50,
            opacity: 10,
            ..Default::default()
        }
        .normalized();
        assert_eq!(cfg.size_px, 48);
        assert_eq!(cfg.opacity, 35);
    }
}
