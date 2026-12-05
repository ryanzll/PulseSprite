//! Tauri commands invoked by the Settings window, and their response DTOs.

use crate::config::{
    FloatingPetConfig, MetricScalesConfig, SensorSourceConfig, SensorSourcePreference,
};
use crate::i18n::{self, AppLanguage};
use crate::platform;
use crate::sensor_helper::{self, SensorPromptKind, SensorRuntimeStatus};
use crate::state::{AppSharedState, SimMetricInput, SimulationState};
use crate::state::user_packs_dir;
use pulsesprite_core::{
    extract_zip_entries, load_pack_from_path, parse_manifest_json, preset_daily_balanced,
    BindingProfile, PackSummary, ResolvedVisual, RgbaImage, SceneDef, ScenePackOverride,
    UnavailableMetric, UnavailablePolicy,
};
use pulsesprite_telemetry::TelemetrySnapshot;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, State};

#[derive(Serialize)]
pub struct ActivePackInfo {
    id: String,
    name: String,
    author: String,
    schema_version: u32,
    source_kind: String,
    path: String,
    is_fallback: bool,
    tray_px: u32,
    loaded_raw_frames: usize,
    has_default_bindings: bool,
    has_scene: bool,
    scene_def: Option<SceneDef>,
    /// Tray layers (id is the per-layer override key, `tray:<id>`).
    tray_layers: Vec<TrayLayerInfo>,
}

#[derive(Serialize)]
pub struct TrayLayerInfo {
    id: String,
    name: String,
    animation: String,
    animation_name: String,
    metric: Option<String>,
    enabled: bool,
}

#[derive(Serialize)]
pub struct FullStateResponse {
    active_pack: ActivePackInfo,
    available_packs: Vec<PackSummary>,
    binding_profile: BindingProfile,
    snapshot: Option<TelemetrySnapshot>,
    resolved: ResolvedVisual,
    paused: bool,
    autostart_enabled: bool,
    simulation: SimulationState,
    pet_config: FloatingPetConfig,
    scene_override: Option<ScenePackOverride>,
    active_composites: Vec<String>,
    packs_dir: String,
    user_packs_dir: String,
    language: AppLanguage,
    unavailable_policy: UnavailablePolicy,
    unavailable_bound: Vec<UnavailableMetric>,
    metric_scales: MetricScalesConfig,
    sensor_status: SensorRuntimeStatus,
    /// Fan-sensor sources (LibreHardwareMonitor / HWiNFO / PawnIO) exist only on Windows.
    sensor_sources_supported: bool,
    dev_mode: bool,
    app_version: String,
}

#[derive(Serialize)]
pub struct PetPreviewFrameDto {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    opacity: u8,
}

#[tauri::command]
pub async fn get_full_state(shared: State<'_, Arc<AppSharedState>>) -> Result<FullStateResponse, String> {
    let active_pack = {
        let pack = shared.pack.lock().unwrap();
        ActivePackInfo {
            id: pack.manifest.id.clone(),
            name: pack.manifest.name.clone(),
            author: pack.manifest.author.clone(),
            schema_version: pack.manifest.schema_version,
            source_kind: pack.source_kind.clone(),
            path: pack.pack_path.to_string_lossy().to_string(),
            is_fallback: pack.is_fallback,
            tray_px: shared.tray_px,
            loaded_raw_frames: pack.loaded_raw_frames,
            has_default_bindings: pack.manifest.default_bindings.is_some(),
            has_scene: pack.scene.is_some(),
            scene_def: pack.scene.as_ref().map(|s| s.def.clone()),
            tray_layers: pack
                .tray
                .as_ref()
                .map(|t| {
                    t.layers
                        .iter()
                        .map(|l| {
                            let anim = l.animation.clone().unwrap_or_default();
                            let anim_name = pack
                                .manifest
                                .animations
                                .get(&anim)
                                .map(|a| a.name.clone())
                                .filter(|n| !n.is_empty())
                                .unwrap_or_else(|| anim.clone());
                            TrayLayerInfo {
                                id: l.id.clone(),
                                name: l.name.clone(),
                                animation: anim,
                                animation_name: anim_name,
                                metric: l.metric.clone(),
                                enabled: l.enabled,
                            }
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }
    };
    let available_packs = shared.available_packs.lock().unwrap().clone();
    let binding_profile = shared.resolver.lock().unwrap().profile().clone();
    let snapshot = shared.snapshot.lock().unwrap().clone();
    let resolved = shared.active_visual.lock().unwrap().clone();
    let paused = *shared.paused.lock().unwrap();
    let simulation = shared.simulation.lock().unwrap().clone();
    let (pet_config, scene_override, language, metric_scales, unavailable_policy) = {
        let cfg = shared.config.lock().unwrap();
        (
            cfg.pet.clone(),
            cfg.scene_overrides.get(&active_pack.id).cloned(),
            cfg.language,
            cfg.metric_scales.clone(),
            cfg.unavailable_policy,
        )
    };
    let unavailable_bound = shared.unavailable.lock().unwrap().clone();
    let active_composites = shared.active_composites.lock().unwrap().clone();
    let sensor_status = shared.current_sensor_status();

    Ok(FullStateResponse {
        active_pack,
        available_packs,
        binding_profile,
        snapshot,
        resolved,
        paused,
        autostart_enabled: platform::is_autostart_enabled(),
        simulation,
        pet_config,
        scene_override,
        active_composites,
        packs_dir: user_packs_dir().to_string_lossy().to_string(),
        user_packs_dir: user_packs_dir().to_string_lossy().to_string(),
        language,
        unavailable_policy,
        unavailable_bound,
        metric_scales,
        sensor_status,
        sensor_sources_supported: sensor_sources_supported(),
        dev_mode: shared.bench.dev_mode,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

fn sensor_sources_supported() -> bool {
    !cfg!(target_os = "macos")
}

#[tauri::command]
pub async fn reset_default_bindings(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<BindingProfile, String> {
    let profile = preset_daily_balanced();
    shared.apply_binding_profile(&app, profile.clone());
    Ok(profile)
}

#[tauri::command]
pub async fn get_pet_preview_frame(
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<PetPreviewFrameDto, String> {
    let (img, opacity) = shared.get_pet_preview_frame();
    Ok(PetPreviewFrameDto {
        width: img.width,
        height: img.height,
        rgba: img.rgba,
        opacity,
    })
}

#[tauri::command]
pub async fn save_binding_profile(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
    profile: BindingProfile,
) -> Result<(), String> {
    shared.apply_binding_profile(&app, profile);
    Ok(())
}

#[tauri::command]
pub async fn select_pack(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
    pack_path: String,
) -> Result<PackSummary, String> {
    shared.rescan_and_reload(&app, Some(PathBuf::from(pack_path).as_path()))
}

#[tauri::command]
pub async fn reload_packs(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<PackSummary, String> {
    shared.rescan_and_reload(&app, None)
}

#[derive(Serialize)]
pub struct TrayPreviewDto {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// The icon last sent to the tray, for the Settings preview (single source of truth).
#[tauri::command]
pub async fn get_tray_preview_frame(shared: State<'_, Arc<AppSharedState>>) -> Result<TrayPreviewDto, String> {
    let img = shared.current_tray_rgba();
    Ok(TrayPreviewDto {
        width: img.width,
        height: img.height,
        rgba: img.rgba,
    })
}

#[tauri::command]
pub async fn set_simulation(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
    enabled: bool,
    metrics: Option<BTreeMap<String, SimMetricInput>>,
) -> Result<(), String> {
    shared.config.lock().unwrap().simulation_enabled = false;
    if let Some(m) = metrics {
        shared.simulation.lock().unwrap().metrics = m;
    }
    if !enabled {
        shared.disable_simulation(&app);
        return Ok(());
    }

    let sim_snap = {
        let mut sim = shared.simulation.lock().unwrap();
        sim.enabled = true;
        sim.build_snapshot()
    };
    shared.apply_telemetry_snapshot(&app, sim_snap);
    Ok(())
}

#[tauri::command]
pub async fn open_packs_folder() -> Result<(), String> {
    let dir = user_packs_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("create packs dir failed: {e}"))?;
    platform::open_folder(&dir)
}

#[tauri::command]
pub async fn import_pack_zip(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
    filename: String,
    bytes: Vec<u8>,
    apply_default_bindings: bool,
) -> Result<PackSummary, String> {
    const MAX_ZIP_BYTES: usize = 20 * 1024 * 1024;
    let s = i18n::strings(shared.current_language());
    if bytes.is_empty() {
        return Err(s.err_import_empty.to_string());
    }
    if bytes.len() > MAX_ZIP_BYTES {
        return Err(format!("{} ({} bytes)", s.err_import_too_large_prefix, bytes.len()));
    }
    if !filename.to_ascii_lowercase().ends_with(".zip") {
        return Err(s.err_import_zip_only.to_string());
    }

    let entries = extract_zip_entries(&bytes)?;
    let manifest_bytes = entries
        .get("manifest.json")
        .ok_or_else(|| s.err_import_missing_manifest.to_string())?;
    let manifest_str = std::str::from_utf8(manifest_bytes)
        .map_err(|e| format!("{}: {e}", s.err_import_invalid_utf8))?;
    let manifest = parse_manifest_json(manifest_str)?;

    let sanitized_id: String = manifest
        .id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe_stem = if sanitized_id.trim_matches('_').is_empty() {
        "imported_pack".to_string()
    } else {
        sanitized_id
    };

    let target_dir = user_packs_dir();
    std::fs::create_dir_all(&target_dir)
        .map_err(|e| format!("{}: {e}", s.err_import_create_dir))?;
    let stage_zip = target_dir.join(format!("{safe_stem}.importing.zip"));
    let target_zip = target_dir.join(format!("{safe_stem}.zip"));

    std::fs::write(&stage_zip, &bytes).map_err(|e| format!("{}: {e}", s.err_import_write_stage))?;
    let validate_res = load_pack_from_path(
        &stage_zip,
        shared.tray_px,
        RgbaImage::new_transparent(shared.tray_px, shared.tray_px),
    );
    if let Err(err) = validate_res {
        let _ = std::fs::remove_file(&stage_zip);
        return Err(format!("{}: {err}", s.err_import_validate));
    }

    if target_zip.exists() {
        let _ = std::fs::remove_file(&target_zip);
    }
    if let Err(err) = std::fs::rename(&stage_zip, &target_zip) {
        let _ = std::fs::remove_file(&stage_zip);
        return Err(format!("{}: {err}", s.err_import_save));
    }

    let summary = shared.rescan_and_reload(&app, Some(&target_zip))?;
    if apply_default_bindings && manifest.default_bindings.is_some() {
        let _ = shared.apply_current_pack_default_bindings(&app);
    }
    Ok(summary)
}

#[tauri::command]
pub async fn apply_pack_default_bindings(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<BindingProfile, String> {
    shared.apply_current_pack_default_bindings(&app)
}

#[tauri::command]
pub async fn set_autostart(enabled: bool) -> Result<bool, String> {
    platform::set_autostart_enabled(enabled)
}

#[tauri::command]
pub async fn toggle_pause(app: AppHandle, shared: State<'_, Arc<AppSharedState>>) -> Result<bool, String> {
    Ok(shared.toggle_pause(&app))
}

#[tauri::command]
pub async fn update_pet_config(
    shared: State<'_, Arc<AppSharedState>>,
    pet_config: FloatingPetConfig,
) -> Result<FloatingPetConfig, String> {
    Ok(shared.apply_pet_config(pet_config))
}

#[tauri::command]
pub async fn reset_pet_position(
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<FloatingPetConfig, String> {
    Ok(shared.reset_pet_position())
}

#[tauri::command]
pub async fn save_scene_override(
    shared: State<'_, Arc<AppSharedState>>,
    pack_id: String,
    override_cfg: ScenePackOverride,
) -> Result<(), String> {
    shared.save_scene_override(pack_id, override_cfg);
    Ok(())
}

#[tauri::command]
pub async fn reset_scene_override(
    shared: State<'_, Arc<AppSharedState>>,
    pack_id: String,
) -> Result<(), String> {
    shared.reset_scene_override(&pack_id);
    Ok(())
}

#[tauri::command]
pub async fn set_language(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
    language: AppLanguage,
) -> Result<AppLanguage, String> {
    Ok(shared.set_language(&app, language))
}

#[tauri::command]
pub async fn set_unavailable_policy(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
    policy: UnavailablePolicy,
) -> Result<UnavailablePolicy, String> {
    shared.set_unavailable_policy(&app, policy);
    Ok(policy)
}

#[tauri::command]
pub async fn update_metric_scales(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
    metric_scales: MetricScalesConfig,
) -> Result<MetricScalesConfig, String> {
    Ok(shared.update_metric_scales(&app, metric_scales))
}

#[tauri::command]
pub async fn reset_metric_scales(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<MetricScalesConfig, String> {
    Ok(shared.update_metric_scales(&app, MetricScalesConfig::default()))
}

#[tauri::command]
pub async fn resolve_sensor_prompt(
    shared: State<'_, Arc<AppSharedState>>,
    action: String,
    remember: bool,
) -> Result<SensorRuntimeStatus, String> {
    let sh = Arc::clone(&shared);
    tauri::async_runtime::spawn_blocking(move || -> Result<SensorRuntimeStatus, String> {
        let helper_port = sh.config.lock().unwrap().sensor_source.helper_http_port;
        match action.as_str() {
            "use_external" => {
                sensor_helper::stop_sensor_helper(helper_port);
                {
                    let mut t = sh.sensor_tracker.lock().unwrap();
                    t.helper_enabled_this_session = false;
                    t.allow_both_this_session = false;
                    t.pending_prompt = None;
                    t.disconnected_dismissed_this_session = false;
                }
                if remember {
                    let mut cfg = sh.config.lock().unwrap();
                    cfg.sensor_source.preference = SensorSourcePreference::ExternalServer;
                    cfg.sensor_source.remembered = true;
                }
                sh.save_config_if_normal();
                Ok(sh.reprobe_sensor_sources())
            }
            "launch_external" => {
                let configured = sh
                    .config
                    .lock()
                    .unwrap()
                    .sensor_source
                    .external_app_path
                    .clone();
                let launched = sensor_helper::launch_external_server(configured.as_deref())?;
                {
                    let mut cfg = sh.config.lock().unwrap();
                    if cfg.sensor_source.external_app_path.is_none() {
                        cfg.sensor_source.external_app_path = Some(launched);
                    }
                    if remember {
                        cfg.sensor_source.preference = SensorSourcePreference::ExternalServer;
                        cfg.sensor_source.remembered = true;
                    }
                }
                {
                    let mut t = sh.sensor_tracker.lock().unwrap();
                    t.helper_enabled_this_session = false;
                    t.allow_both_this_session = false;
                    t.pending_prompt = None;
                    t.disconnected_dismissed_this_session = false;
                }
                sh.save_config_if_normal();
                thread::sleep(Duration::from_millis(1200));
                Ok(sh.reprobe_sensor_sources())
            }
            "use_builtin_pawnio" | "run_both" => {
                let run_both = action == "run_both";
                if !sensor_helper::is_pawnio_installed() {
                    let ok = sensor_helper::install_pawnio()?;
                    if !ok {
                        return Err("PawnIO installation did not complete".to_string());
                    }
                }
                sensor_helper::start_sensor_helper(helper_port)?;
                {
                    let mut t = sh.sensor_tracker.lock().unwrap();
                    t.helper_enabled_this_session = true;
                    t.allow_both_this_session = run_both;
                    t.pending_prompt = None;
                    t.disconnected_dismissed_this_session = false;
                }
                if remember {
                    let mut cfg = sh.config.lock().unwrap();
                    cfg.sensor_source.preference = SensorSourcePreference::BuiltinPawnIo;
                    cfg.sensor_source.remembered = true;
                }
                sh.save_config_if_normal();
                Ok(sh.current_sensor_status())
            }
            "disable_fan" => {
                sensor_helper::stop_sensor_helper(helper_port);
                {
                    let mut t = sh.sensor_tracker.lock().unwrap();
                    t.helper_enabled_this_session = false;
                    t.allow_both_this_session = false;
                    t.pending_prompt = None;
                    t.disconnected_dismissed_this_session = true;
                }
                if remember {
                    let mut cfg = sh.config.lock().unwrap();
                    cfg.sensor_source.preference = SensorSourcePreference::Disabled;
                    cfg.sensor_source.remembered = true;
                }
                sh.save_config_if_normal();
                Ok(sh.current_sensor_status())
            }
            "dismiss" => {
                {
                    let mut t = sh.sensor_tracker.lock().unwrap();
                    if t.pending_prompt == Some(SensorPromptKind::ExternalDisconnected) {
                        t.disconnected_dismissed_this_session = true;
                    }
                    t.pending_prompt = None;
                }
                Ok(sh.current_sensor_status())
            }
            other => Err(format!("unknown sensor prompt action: {other}")),
        }
    })
    .await
    .map_err(|e| format!("task join error: {e}"))?
}

#[tauri::command]
pub async fn update_sensor_source_config(
    shared: State<'_, Arc<AppSharedState>>,
    sensor_source: SensorSourceConfig,
) -> Result<SensorRuntimeStatus, String> {
    let sh = Arc::clone(&shared);
    tauri::async_runtime::spawn_blocking(move || -> Result<SensorRuntimeStatus, String> {
        let next = sensor_source.normalized();
        let prev_port = sh.config.lock().unwrap().sensor_source.helper_http_port;

        if next.preference == SensorSourcePreference::BuiltinPawnIo {
            // Install & start before committing preference so UAC cancellation rolls back cleanly.
            if !sensor_helper::is_pawnio_installed() {
                let ok = sensor_helper::install_pawnio()?;
                if !ok {
                    return Err("PawnIO installation did not complete".to_string());
                }
            }
            sensor_helper::start_sensor_helper(next.helper_http_port)?;
            {
                let mut cfg = sh.config.lock().unwrap();
                cfg.sensor_source = next.clone();
            }
            {
                let mut t = sh.sensor_tracker.lock().unwrap();
                t.helper_enabled_this_session = true;
                t.pending_prompt = None;
            }
            sh.save_config_if_normal();
        } else {
            sensor_helper::stop_sensor_helper(prev_port);
            {
                let mut t = sh.sensor_tracker.lock().unwrap();
                t.helper_enabled_this_session = false;
                t.allow_both_this_session = false;
            }
            {
                let mut cfg = sh.config.lock().unwrap();
                cfg.sensor_source = next;
            }
            sh.save_config_if_normal();
        }

        Ok(sh.reprobe_sensor_sources())
    })
    .await
    .map_err(|e| format!("task join error: {e}"))?
}

#[tauri::command]
pub async fn install_pawnio_driver(
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<SensorRuntimeStatus, String> {
    let sh = Arc::clone(&shared);
    tauri::async_runtime::spawn_blocking(move || -> Result<SensorRuntimeStatus, String> {
        let ok = sensor_helper::install_pawnio()?;
        if !ok {
            return Err("PawnIO installation did not complete".to_string());
        }
        Ok(sh.current_sensor_status())
    })
    .await
    .map_err(|e| format!("task join error: {e}"))?
}

#[tauri::command]
pub async fn start_builtin_sensor_helper(
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<SensorRuntimeStatus, String> {
    let sh = Arc::clone(&shared);
    tauri::async_runtime::spawn_blocking(move || -> Result<SensorRuntimeStatus, String> {
        let port = sh.config.lock().unwrap().sensor_source.helper_http_port;
        if !sensor_helper::is_pawnio_installed() {
            let ok = sensor_helper::install_pawnio()?;
            if !ok {
                return Err("PawnIO installation did not complete".to_string());
            }
        }
        sensor_helper::start_sensor_helper(port)?;
        {
            let mut t = sh.sensor_tracker.lock().unwrap();
            t.helper_enabled_this_session = true;
            t.pending_prompt = None;
        }
        Ok(sh.current_sensor_status())
    })
    .await
    .map_err(|e| format!("task join error: {e}"))?
}

#[tauri::command]
pub async fn stop_builtin_sensor_helper(
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<SensorRuntimeStatus, String> {
    let port = shared.config.lock().unwrap().sensor_source.helper_http_port;
    sensor_helper::stop_sensor_helper(port);
    {
        let mut t = shared.sensor_tracker.lock().unwrap();
        t.helper_enabled_this_session = false;
        t.allow_both_this_session = false;
    }
    Ok(shared.current_sensor_status())
}

#[tauri::command]
pub async fn launch_external_sensor_app(
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<SensorRuntimeStatus, String> {
    let sh = Arc::clone(&shared);
    tauri::async_runtime::spawn_blocking(move || -> Result<SensorRuntimeStatus, String> {
        let configured = sh
            .config
            .lock()
            .unwrap()
            .sensor_source
            .external_app_path
            .clone();
        let launched = sensor_helper::launch_external_server(configured.as_deref())?;
        {
            let mut cfg = sh.config.lock().unwrap();
            if cfg.sensor_source.external_app_path.is_none() {
                cfg.sensor_source.external_app_path = Some(launched);
            }
        }
        sh.save_config_if_normal();
        thread::sleep(Duration::from_millis(1000));
        Ok(sh.reprobe_sensor_sources())
    })
    .await
    .map_err(|e| format!("task join error: {e}"))?
}

#[tauri::command]
pub async fn browse_external_sensor_app(
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<Option<SensorRuntimeStatus>, String> {
    let sh = Arc::clone(&shared);
    tauri::async_runtime::spawn_blocking(move || -> Option<SensorRuntimeStatus> {
        let picked = sensor_helper::pick_executable_file_dialog()?;
        {
            let mut cfg = sh.config.lock().unwrap();
            cfg.sensor_source.external_app_path = Some(picked);
        }
        sh.save_config_if_normal();
        Some(sh.current_sensor_status())
    })
    .await
    .map_err(|e| format!("task join error: {e}"))
}

#[tauri::command]
pub async fn reprobe_sensor_sources(
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<SensorRuntimeStatus, String> {
    let sh = Arc::clone(&shared);
    tauri::async_runtime::spawn_blocking(move || sh.reprobe_sensor_sources())
        .await
        .map_err(|e| format!("task join error: {e}"))
}

