mod config;
mod i18n;
mod pet_window;
mod sensor_helper;
mod tray;
mod win_platform;

use config::{
    load_app_config, FloatingPetConfig, MetricScalesConfig, SensorSourceConfig,
    SensorSourcePreference,
};
use i18n::AppLanguage;
use pulsesprite_core::{
    extract_zip_entries, load_pack_from_path, parse_manifest_json, preset_daily_balanced,
    BindingProfile, FillStyle, HysteresisChannel, MoodTintLevel, PackSummary, ResolvedVisual,
    RgbaImage, SceneDef, ScenePackOverride, UnavailableMetric, UnavailablePolicy,
    TRAY_REFRESH_INTERVAL_MS,
};
use pulsesprite_telemetry::{probe_external_sensor_server, TelemetryCollector, TelemetrySnapshot};
use pet_window::{PetWindowCommand, PetWindowEvent, PetWindowHandle, PetWindowInit};
use sensor_helper::{SensorPromptKind, SensorRuntimeStatus};
use serde::Serialize;
use std::collections::BTreeMap;
use std::env;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, RunEvent, State, WindowEvent};
use tray::{
    build_tray, close_settings_window as close_settings_window_impl, open_settings_window,
    primary_packs_dir, start_tray_ui_worker, user_packs_dir, AppSharedState, BenchConfig,
    SimMetricInput, SimulationState, SETTINGS_WINDOW_LABEL,
};

#[derive(Serialize)]
struct ActivePackInfo {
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
    states: Vec<String>,
    pack_props: Vec<String>,
    /// Tray layers (id is the per-layer override key, `tray:<id>`).
    tray_layers: Vec<TrayLayerInfo>,
}

#[derive(Serialize)]
struct TrayLayerInfo {
    id: String,
    name: String,
    animation: String,
    animation_name: String,
    metric: Option<String>,
    enabled: bool,
}

#[derive(Serialize)]
struct FullStateResponse {
    active_pack: ActivePackInfo,
    available_packs: Vec<PackSummary>,
    binding_profile: BindingProfile,
    snapshot: Option<TelemetrySnapshot>,
    resolved: ResolvedVisual,
    channels: BTreeMap<String, HysteresisChannel>,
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
struct PreviewFrameDto {
    duration_ms: u32,
    rgba: Vec<u8>,
}

#[derive(Serialize)]
struct PreviewPayload {
    width: u32,
    height: u32,
    frames: Vec<PreviewFrameDto>,
}

#[derive(Serialize)]
struct PetPreviewFrameDto {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    opacity: u8,
}

#[tauri::command]
async fn get_full_state(shared: State<'_, Arc<AppSharedState>>) -> Result<FullStateResponse, String> {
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
            tray_px: pack.cache.target_px(),
            loaded_raw_frames: pack.loaded_raw_frames,
            has_default_bindings: pack.manifest.default_bindings.is_some(),
            has_scene: pack.scene.is_some(),
            scene_def: pack.scene.as_ref().map(|s| s.def.clone()),
            states: Vec::new(),
            pack_props: Vec::new(),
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
    let channels = shared.channel_states();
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
        channels,
        paused,
        autostart_enabled: win_platform::is_autostart_enabled(),
        simulation,
        pet_config,
        scene_override,
        active_composites,
        packs_dir: primary_packs_dir().to_string_lossy().to_string(),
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
async fn reset_default_bindings(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<BindingProfile, String> {
    let profile = preset_daily_balanced();
    shared.apply_binding_profile(&app, profile.clone());
    Ok(profile)
}

#[tauri::command]
async fn get_pet_preview_frame(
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
async fn save_binding_profile(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
    profile: BindingProfile,
) -> Result<(), String> {
    shared.apply_binding_profile(&app, profile);
    Ok(())
}

#[tauri::command]
async fn select_pack(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
    pack_path: String,
) -> Result<PackSummary, String> {
    shared.rescan_and_reload(&app, Some(PathBuf::from(pack_path).as_path()))
}

#[tauri::command]
async fn reload_packs(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<PackSummary, String> {
    shared.rescan_and_reload(&app, None)
}

#[derive(Serialize)]
struct TrayPreviewDto {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// The icon last sent to the tray, for the Settings preview (single source of truth).
#[tauri::command]
async fn get_tray_preview_frame(shared: State<'_, Arc<AppSharedState>>) -> Result<TrayPreviewDto, String> {
    let img = shared.current_tray_rgba();
    Ok(TrayPreviewDto {
        width: img.width,
        height: img.height,
        rgba: img.rgba,
    })
}

#[tauri::command]
async fn get_pack_preview_frames(
    shared: State<'_, Arc<AppSharedState>>,
    state: String,
    mood: MoodTintLevel,
    tint_color: Option<String>,
    tint_strength_pct: Option<u8>,
    fill_style: FillStyle,
    fill_level: u8,
    fill_color: String,
) -> Result<PreviewPayload, String> {
    let combo = shared.get_or_build_combo(
        &state,
        mood,
        tint_color.as_deref(),
        tint_strength_pct.unwrap_or(0),
        fill_style,
        fill_level,
        &fill_color,
    );
    let width = combo.frames.first().map(|f| f.width).unwrap_or(shared.tray_px);
    let height = combo
        .frames
        .first()
        .map(|f| f.height)
        .unwrap_or(shared.tray_px);
    let frames = combo
        .frames
        .into_iter()
        .map(|f| PreviewFrameDto {
            duration_ms: f.duration_ms,
            rgba: f.rgba,
        })
        .collect();
    Ok(PreviewPayload {
        width,
        height,
        frames,
    })
}

#[tauri::command]
async fn set_simulation(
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
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    shared.apply_telemetry_snapshot(&app, sim_snap, now_ms);
    Ok(())
}

#[tauri::command]
async fn open_packs_folder() -> Result<(), String> {
    let dir = user_packs_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("create packs dir failed: {e}"))?;
    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg(&dir)
            .spawn()
            .map_err(|e| format!("failed to launch explorer: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&dir)
            .spawn()
            .map_err(|e| format!("failed to launch Finder: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
async fn import_pack_zip(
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
        shared.preferred_src,
        shared.needs_pad,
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
async fn apply_pack_default_bindings(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<BindingProfile, String> {
    shared.apply_current_pack_default_bindings(&app)
}

#[tauri::command]
async fn set_autostart(enabled: bool) -> Result<bool, String> {
    win_platform::set_autostart_enabled(enabled)
}

#[tauri::command]
async fn toggle_pause(app: AppHandle, shared: State<'_, Arc<AppSharedState>>) -> Result<bool, String> {
    Ok(shared.toggle_pause(&app))
}

#[tauri::command]
async fn close_settings_window(app: AppHandle, shared: State<'_, Arc<AppSharedState>>) -> Result<(), String> {
    close_settings_window_impl(&app, &shared);
    Ok(())
}

#[tauri::command]
async fn update_pet_config(
    shared: State<'_, Arc<AppSharedState>>,
    pet_config: FloatingPetConfig,
) -> Result<FloatingPetConfig, String> {
    Ok(shared.apply_pet_config(pet_config))
}

#[tauri::command]
async fn reset_pet_position(
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<FloatingPetConfig, String> {
    Ok(shared.reset_pet_position())
}

#[tauri::command]
async fn save_scene_override(
    shared: State<'_, Arc<AppSharedState>>,
    pack_id: String,
    override_cfg: ScenePackOverride,
) -> Result<(), String> {
    shared.save_scene_override(pack_id, override_cfg);
    Ok(())
}

#[tauri::command]
async fn reset_scene_override(
    shared: State<'_, Arc<AppSharedState>>,
    pack_id: String,
) -> Result<(), String> {
    shared.reset_scene_override(&pack_id);
    Ok(())
}

#[tauri::command]
async fn set_language(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
    language: AppLanguage,
) -> Result<AppLanguage, String> {
    Ok(shared.set_language(&app, language))
}

#[tauri::command]
async fn set_unavailable_policy(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
    policy: UnavailablePolicy,
) -> Result<UnavailablePolicy, String> {
    shared.set_unavailable_policy(&app, policy);
    Ok(policy)
}

#[tauri::command]
async fn update_metric_scales(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
    metric_scales: MetricScalesConfig,
) -> Result<MetricScalesConfig, String> {
    Ok(shared.update_metric_scales(&app, metric_scales))
}

#[tauri::command]
async fn reset_metric_scales(
    app: AppHandle,
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<MetricScalesConfig, String> {
    Ok(shared.update_metric_scales(&app, MetricScalesConfig::default()))
}

#[tauri::command]
async fn resolve_sensor_prompt(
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
async fn update_sensor_source_config(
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
async fn install_pawnio_driver(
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
async fn start_builtin_sensor_helper(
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
async fn stop_builtin_sensor_helper(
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
async fn launch_external_sensor_app(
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
async fn browse_external_sensor_app(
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
async fn reprobe_sensor_sources(
    shared: State<'_, Arc<AppSharedState>>,
) -> Result<SensorRuntimeStatus, String> {
    let sh = Arc::clone(&shared);
    tauri::async_runtime::spawn_blocking(move || sh.reprobe_sensor_sources())
        .await
        .map_err(|e| format!("task join error: {e}"))
}

fn parse_cli_config() -> BenchConfig {
    let mut cfg = BenchConfig {
        pack_dir: None,
        fixed_visual: false,
        fps: 2.0,
        paused: false,
        state: "busy".to_string(),
        prop: "mem".to_string(),
        open_window_after_sec: None,
        close_window_after_sec: None,
        info_out: None,
        disable_telemetry: false,
        allow_multiple: false,
        test_prop_switch: false,
        dev_mode: false,
    };

    for arg in env::args().skip(1) {
        if let Some(v) = arg.strip_prefix("--pack-dir=") {
            cfg.pack_dir = Some(PathBuf::from(v));
        } else if let Some(v) = arg.strip_prefix("--bench-fps=") {
            cfg.fixed_visual = true;
            if let Ok(parsed) = v.parse::<f64>() {
                cfg.fps = parsed.clamp(0.1, 10.0);
            }
        } else if arg == "--bench-paused" {
            cfg.fixed_visual = true;
            cfg.paused = true;
        } else if let Some(v) = arg.strip_prefix("--bench-state=") {
            cfg.fixed_visual = true;
            cfg.state = v.to_string();
        } else if let Some(v) = arg.strip_prefix("--bench-prop=") {
            cfg.fixed_visual = true;
            cfg.prop = v.to_string();
        } else if let Some(v) = arg.strip_prefix("--bench-open-window-after=") {
            if let Ok(sec) = v.parse::<u64>() {
                cfg.open_window_after_sec = Some(sec);
            }
        } else if let Some(v) = arg.strip_prefix("--bench-close-window-after=") {
            if let Ok(sec) = v.parse::<u64>() {
                cfg.close_window_after_sec = Some(sec);
            }
        } else if let Some(v) = arg.strip_prefix("--bench-info-out=") {
            cfg.info_out = Some(PathBuf::from(v));
        } else if arg == "--disable-telemetry" {
            cfg.disable_telemetry = true;
        } else if arg == "--allow-multiple" {
            cfg.allow_multiple = true;
        } else if arg == "--bench-test-prop-switch" {
            cfg.test_prop_switch = true;
        } else if arg == "--dev" {
            cfg.dev_mode = true;
        }
    }

    cfg
}

fn spawn_background_workers(app: AppHandle, shared: Arc<AppSharedState>) {
    // 1. Animation loop: the tray picks its frame from elapsed time x target fps and is refreshed
    // at most once per TRAY_REFRESH_INTERVAL_MS (10 fps ceiling); the scene pet shares the cadence.
    let shared_anim = Arc::clone(&shared);
    thread::spawn(move || loop {
        if *shared_anim.paused.lock().unwrap() {
            // Forget the last tick so the pause is not counted as animation time.
            shared_anim.tray_clock.lock().unwrap().1 = None;
            *shared_anim.last_scene_tick.lock().unwrap() = Instant::now();
            thread::sleep(Duration::from_millis(250));
            continue;
        }

        thread::sleep(Duration::from_millis(TRAY_REFRESH_INTERVAL_MS));

        if *shared_anim.paused.lock().unwrap() {
            continue;
        }

        if let Some(next_icon) = shared_anim.tick_tray_icon() {
            shared_anim.dispatch_tray_icon(next_icon);
        }
        shared_anim.render_and_dispatch_pet_frame();
    });

    // 2. Real hardware / simulation telemetry thread (1s cadence)
    if !shared.bench.disable_telemetry {
        let app_tel = app.clone();
        let shared_tel = Arc::clone(&shared);
        thread::spawn(move || {
            let mut collector = TelemetryCollector::new();
            let started = Instant::now();

            if !shared_tel.is_bench_mode() {
                thread::sleep(Duration::from_millis(800));
                let ss_cfg = shared_tel.config.lock().unwrap().sensor_source.clone();
                let mut ext_name = probe_external_sensor_server(ss_cfg.external_http_port);

                // If not already running and auto-launch is enabled with an explicit path, launch it first.
                if ext_name.is_none()
                    && ss_cfg.auto_launch_external
                    && matches!(
                        ss_cfg.preference,
                        SensorSourcePreference::Ask | SensorSourcePreference::ExternalServer
                    )
                {
                    if let Some(configured_path) = ss_cfg
                        .external_app_path
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        if let Err(err) = sensor_helper::launch_external_server(Some(configured_path)) {
                            eprintln!("[PulseSprite] Auto-launch external server failed: {err}");
                        } else {
                            for _ in 0..8 {
                                thread::sleep(Duration::from_millis(500));
                                ext_name = probe_external_sensor_server(ss_cfg.external_http_port);
                                if ext_name.is_some() {
                                    break;
                                }
                            }
                        }
                    }
                }

                let mut open_settings_for_prompt = false;
                let mut auto_start_helper = false;

                {
                    let mut t = shared_tel.sensor_tracker.lock().unwrap();
                    t.startup_checked = true;
                    t.last_external_online = ext_name.is_some();
                    t.last_external_name = ext_name.clone();
                    if ext_name.is_some() {
                        t.session_had_external = true;
                    }

                    match ss_cfg.preference {
                        SensorSourcePreference::BuiltinPawnIo if ss_cfg.remembered => {
                            if ext_name.is_some() {
                                // External server is already running while BuiltinPawnIo was remembered -> ask whether to run both or switch.
                                t.pending_prompt = Some(SensorPromptKind::StartupConflictBoth);
                                open_settings_for_prompt = true;
                            } else if sensor_helper::is_pawnio_installed()
                                && sensor_helper::find_helper_exe().is_some()
                            {
                                t.helper_enabled_this_session = true;
                                auto_start_helper = true;
                            } else {
                                t.pending_prompt = Some(SensorPromptKind::StartupNoServer);
                                open_settings_for_prompt = true;
                            }
                        }
                        SensorSourcePreference::Disabled if ss_cfg.remembered => {}
                        SensorSourcePreference::ExternalServer if ss_cfg.remembered => {}
                        _ => {
                            // The "install a sensor bridge" prompt is Windows-only: macOS reads
                            // temperatures/fans natively, so never pop the settings window for it.
                            if ext_name.is_none() && cfg!(windows) {
                                t.pending_prompt = Some(SensorPromptKind::StartupNoServer);
                                open_settings_for_prompt = true;
                            }
                        }
                    }
                }

                if auto_start_helper {
                    if let Err(err) = sensor_helper::start_sensor_helper(ss_cfg.helper_http_port) {
                        eprintln!("[PulseSprite] Auto-start sensor helper failed: {err}");
                        let mut t = shared_tel.sensor_tracker.lock().unwrap();
                        t.helper_enabled_this_session = false;
                        t.pending_prompt = Some(SensorPromptKind::StartupNoServer);
                        open_settings_for_prompt = true;
                    }
                }

                if open_settings_for_prompt {
                    let app_h = app_tel.clone();
                    let sh = Arc::clone(&shared_tel);
                    let _ = app_tel.run_on_main_thread(move || {
                        open_settings_window(&app_h, &sh);
                    });
                }
            }

            let mut metric_hold = pulsesprite_core::MetricHold::new();
            loop {
                thread::sleep(Duration::from_secs(1));
                let sim_snap = {
                    let sim = shared_tel.simulation.lock().unwrap();
                    if sim.enabled {
                        Some(sim.build_snapshot())
                    } else {
                        None
                    }
                };
                let snap = match sim_snap {
                    Some(s) => s,
                    None => {
                        collector.set_bridge_config(shared_tel.current_bridge_config());
                        let mut real = collector.sample();
                        // Ride out transient read failures (up to 3 samples) before reporting
                        // a previously readable metric as unavailable.
                        metric_hold.apply(&mut real);
                        if !shared_tel.is_bench_mode() {
                            shared_tel.handle_real_telemetry_tick(&app_tel, &shared_tel, &real);
                        }
                        shared_tel.record_real_snapshot(real.clone());
                        real
                    }
                };
                let now_ms = started.elapsed().as_millis() as u64;
                shared_tel.apply_telemetry_snapshot(&app_tel, snap, now_ms);
            }
        });
    }

    // 3. Optional benchmark open/close Settings WebView2 schedule
    let open_at = shared.bench.open_window_after_sec;
    let close_at = shared.bench.close_window_after_sec;
    if open_at.is_some() || close_at.is_some() {
        let app_bench = app.clone();
        let shared_bench = Arc::clone(&shared);
        thread::spawn(move || {
            let mut elapsed = 0u64;
            let max_t = open_at.into_iter().chain(close_at).max().unwrap_or(0);
            while elapsed <= max_t {
                if Some(elapsed) == open_at {
                    let app_h = app_bench.clone();
                    let sh = Arc::clone(&shared_bench);
                    let _ = app_bench.run_on_main_thread(move || {
                        tray::open_settings_window(&app_h, &sh);
                    });
                }
                if Some(elapsed) == close_at {
                    let app_h = app_bench.clone();
                    let sh = Arc::clone(&shared_bench);
                    let _ = app_bench.run_on_main_thread(move || {
                        tray::close_settings_window(&app_h, &sh);
                    });
                }
                thread::sleep(Duration::from_secs(1));
                elapsed += 1;
            }
        });
    }

    // 4. Optional main-thread deadlock regression test (--bench-test-prop-switch)
    if shared.bench.test_prop_switch {
        let app_test = app.clone();
        let shared_test = Arc::clone(&shared);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(1200));
            let app_h = app_test.clone();
            let sh = Arc::clone(&shared_test);
            let _ = app_test.run_on_main_thread(move || {
                let has_snap = sh.snapshot.lock().unwrap().is_some();
                if !has_snap {
                    let fallback_snap = SimulationState::default().build_snapshot();
                    sh.apply_telemetry_snapshot(&app_h, fallback_snap, 100);
                }
                let mut profile = sh.resolver.lock().unwrap().profile().clone();
                profile.tray_mode = pulsesprite_core::TrayMode::AutoParallel;
                profile.tray_bindings.fill_gauge.style = pulsesprite_core::FillStyle::Body;
                profile.tray_bindings.fill_gauge.metric = "fan.cpu".to_string();
                profile.tray_bindings.fill_gauge.range = [800.0, 3500.0];
                sh.apply_binding_profile(&app_h, profile);
                let _ = sh.toggle_pause(&app_h);
                let _ = sh.toggle_pause(&app_h);
                sh.write_bench_info(&app_h, None);
            });
        });
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let bench = parse_cli_config();
    let _single_instance_guard = if !bench.allow_multiple {
        match win_platform::SingleInstanceGuard::acquire() {
            Some(guard) => Some(guard),
            None => {
                eprintln!("[PulseSprite] Another instance is already running; exiting cleanly.");
                return;
            }
        }
    } else {
        None
    };

    let is_bench = bench.fixed_visual || bench.info_out.is_some();
    let config = if is_bench {
        Default::default()
    } else {
        load_app_config()
    };

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .on_window_event(|window, event| {
            if window.label() == SETTINGS_WINDOW_LABEL {
                if let WindowEvent::Destroyed = event {
                    let shared = window.state::<Arc<AppSharedState>>();
                    shared.disable_simulation(window.app_handle());
                    shared.write_bench_info(window.app_handle(), Some(false));
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_full_state,
            reset_default_bindings,
            save_binding_profile,
            select_pack,
            reload_packs,
            get_pack_preview_frames,
            get_tray_preview_frame,
            get_pet_preview_frame,
            set_simulation,
            open_packs_folder,
            import_pack_zip,
            apply_pack_default_bindings,
            set_autostart,
            toggle_pause,
            close_settings_window,
            update_pet_config,
            reset_pet_position,
            save_scene_override,
            reset_scene_override,
            set_language,
            update_metric_scales,
            reset_metric_scales,
            resolve_sensor_prompt,
            update_sensor_source_config,
            install_pawnio_driver,
            start_builtin_sensor_helper,
            stop_builtin_sensor_helper,
            launch_external_sensor_app,
            browse_external_sensor_app,
            reprobe_sensor_sources,
            set_unavailable_policy
        ])
        .setup(move |app| {
            // Menu-bar tray app: no Dock icon and no app menu bar takeover.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            // Initialize shared state after Tauri configures Per-Monitor V2 DPI awareness so
            // GetDpiForSystem() returns the real display scaling (e.g. 144 at 150%, not 96).
            let shared = Arc::new(AppSharedState::init(bench, config));
            app.manage(Arc::clone(&shared));

            let handle = app.handle().clone();
            build_tray(&handle, Arc::clone(&shared))?;
            start_tray_ui_worker(handle.clone(), Arc::clone(&shared));

            let (pet_cfg, init_lang) = {
                let cfg = shared.config.lock().unwrap();
                (cfg.pet.clone(), cfg.language)
            };
            if let Ok((pet_handle, pet_rx)) = PetWindowHandle::spawn(PetWindowInit {
                visible: pet_cfg.enabled,
                click_through: pet_cfg.click_through,
                show_metrics: pet_cfg.show_metrics,
                size_px: pet_cfg.size_px,
                opacity: pet_cfg.opacity,
                x: pet_cfg.x,
                y: pet_cfg.y,
                language: init_lang,
            }) {
                *shared.pet_window.lock().unwrap() = Some(pet_handle);
                shared.render_and_dispatch_pet_frame();

                let app_pet = handle.clone();
                let sh_pet = Arc::clone(&shared);
                let _ = thread::Builder::new()
                    .name("pet-event-worker".to_string())
                    .spawn(move || {
                        while let Ok(ev) = pet_rx.recv() {
                            match ev {
                                PetWindowEvent::PositionChanged(x, y) => {
                                    sh_pet.update_pet_position(x, y);
                                }
                                PetWindowEvent::OpenSettings => {
                                    let app_h = app_pet.clone();
                                    let sh = Arc::clone(&sh_pet);
                                    let _ = app_pet.run_on_main_thread(move || {
                                        open_settings_window(&app_h, &sh);
                                    });
                                }
                                PetWindowEvent::ToggleClickThrough => {
                                    let mut cur = sh_pet.config.lock().unwrap().pet.clone();
                                    cur.click_through = !cur.click_through;
                                    sh_pet.apply_pet_config(cur);
                                }
                                PetWindowEvent::ToggleShowMetrics => {
                                    let mut cur = sh_pet.config.lock().unwrap().pet.clone();
                                    cur.show_metrics = !cur.show_metrics;
                                    sh_pet.apply_pet_config(cur);
                                }
                                PetWindowEvent::SetSize(sz) => {
                                    let mut cur = sh_pet.config.lock().unwrap().pet.clone();
                                    cur.size_px = sz;
                                    sh_pet.apply_pet_config(cur);
                                }
                                PetWindowEvent::Hide => {
                                    let mut cur = sh_pet.config.lock().unwrap().pet.clone();
                                    cur.enabled = false;
                                    sh_pet.apply_pet_config(cur);
                                }
                            }
                        }
                    });
            }

            shared.write_bench_info(&handle, Some(false));
            spawn_background_workers(handle, shared);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building PulseSprite Tauri application");

    app.run(|app_handle, event| {
        if let RunEvent::ExitRequested { api, code, .. } = event {
            if code.is_none() {
                api.prevent_exit();
            }
        } else if let RunEvent::Exit = event {
            if let Some(shared) = app_handle.try_state::<Arc<AppSharedState>>() {
                shared.shutdown_sensor_helper_if_any();
                shared.send_pet_command(PetWindowCommand::Shutdown);
            }
        }
    });
}
