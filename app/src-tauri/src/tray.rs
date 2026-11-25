use crate::config::{save_app_config, AppConfig, FloatingPetConfig};
use crate::i18n::{self, AppLanguage};
use crate::pet_window::{PetWindowCommand, PetWindowHandle};
use crate::win_platform::{is_autostart_enabled, set_autostart_enabled};
use pacespirit_core::{
    build_fallback_pack, decode_rgba8_png, load_pack_from_path, preset_by_id, render_pet_canvas,
    scan_available_packs, select_pet_metrics, BindingProfile, BindingResolver, FrameScheduler,
    HysteresisChannel, LoadedPackV2, MoodTintLevel, PackSummary, PetRenderOptions, ResolvedVisual,
    RgbaImage, ScenePackOverride, SceneRuntime, TrayFrame,
};
use pacespirit_telemetry::{RawTelemetrySample, TelemetrySnapshot, STANDARD_METRIC_KEYS};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, Wry};

pub const MAIN_TRAY_ID: &str = "main-tray";
pub const SETTINGS_WINDOW_LABEL: &str = "settings";
const FALLBACK_PNG_BYTES: &[u8] = include_bytes!("../icons/32x32.png");

#[derive(Clone)]
pub struct TrayMenuLabels {
    pub settings: &'static str,
    pub pet_toggle: &'static str,
    pub pet_lock: &'static str,
    pub pet_reset: &'static str,
    pub preset_daily: &'static str,
    pub preset_gaming: &'static str,
    pub preset_quiet: &'static str,
    pub pause: &'static str,
    pub reload: &'static str,
    pub autostart: &'static str,
    pub language: &'static str,
    pub quit: &'static str,
}

#[derive(Clone)]
pub struct TrayMenuItems {
    pub settings: MenuItem<Wry>,
    pub pet_toggle: MenuItem<Wry>,
    pub pet_lock: MenuItem<Wry>,
    pub pet_reset: MenuItem<Wry>,
    pub preset_daily: MenuItem<Wry>,
    pub preset_gaming: MenuItem<Wry>,
    pub preset_quiet: MenuItem<Wry>,
    pub pause: MenuItem<Wry>,
    pub reload: MenuItem<Wry>,
    pub autostart: MenuItem<Wry>,
    pub language: MenuItem<Wry>,
    pub quit: MenuItem<Wry>,
}

pub enum TrayUiUpdate {
    SetIcon(Image<'static>),
    SetTooltip(String),
    SetPauseText(&'static str),
    SetAutostartText(&'static str),
    SetPetToggleText(&'static str),
    SetPetLockText(&'static str),
    RefreshAllMenuTexts(TrayMenuLabels),
}

#[derive(Debug, Clone)]
pub struct BenchConfig {
    pub pack_dir: Option<PathBuf>,
    pub fixed_visual: bool,
    pub fps: f64,
    pub paused: bool,
    pub state: String,
    pub prop: String,
    pub open_window_after_sec: Option<u64>,
    pub close_window_after_sec: Option<u64>,
    pub info_out: Option<PathBuf>,
    pub disable_telemetry: bool,
    pub allow_multiple: bool,
    pub test_prop_switch: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BenchInfoPayload {
    pub pack_id: String,
    pub pack_name: String,
    pub pack_path: String,
    pub is_fallback: bool,
    pub has_scene: bool,
    pub fps: f64,
    pub paused: bool,
    pub state: String,
    pub prop: String,
    pub tray_px: u32,
    pub loaded_raw_frames: usize,
    pub precomposited_count: usize,
    pub window_open: bool,
    pub telemetry_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimMetricInput {
    pub value: f64,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulationState {
    pub enabled: bool,
    pub metrics: BTreeMap<String, SimMetricInput>,
}

impl Default for SimulationState {
    fn default() -> Self {
        let mut metrics = BTreeMap::new();
        let defaults = [
            ("cpu.usage", 22.0, true),
            ("gpu.usage", 18.0, true),
            ("mem.usage", 56.0, true),
            ("disk.usage", 8.0, true),
            ("net.speed", 4.5, true),
            ("temp.cpu", 54.0, true),
            ("temp.gpu", 48.0, false),
            ("fan.rpm", 1600.0, false),
            ("battery.level", 85.0, false),
        ];
        for (k, v, avail) in defaults {
            metrics.insert(
                k.to_string(),
                SimMetricInput {
                    value: v,
                    available: avail,
                },
            );
        }
        Self {
            enabled: false,
            metrics,
        }
    }
}

impl SimulationState {
    pub fn build_snapshot(&self) -> TelemetrySnapshot {
        let val = |key: &str| -> Option<(f64, String)> {
            self.metrics
                .get(key)
                .filter(|m| m.available)
                .map(|m| (m.value, "Simulation".to_string()))
        };
        let mem = val("mem.usage").map(|(pct, src)| {
            let clamped = pct.clamp(0.0, 100.0);
            let total_mb = 16384.0;
            (total_mb * (clamped / 100.0), total_mb, clamped, src)
        });
        let bat = val("battery.level").map(|(pct, src)| (pct, true, src));
        let fan = val("fan.rpm").map(|(rpm, src)| (rpm.max(0.0).round() as u32, src));
        let net = val("net.speed");

        let mut raw = RawTelemetrySample {
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            platform: "windows (sim)".to_string(),
            elevated: false,
            cpu_usage: val("cpu.usage"),
            gpu_usage: val("gpu.usage"),
            memory: mem,
            disk_usage: val("disk.usage"),
            disk_read_mbps: Some(1.2),
            disk_write_mbps: Some(0.4),
            net_rx_kbps: net.as_ref().map(|(mbps, _)| mbps * 800.0),
            net_tx_kbps: net.as_ref().map(|(mbps, _)| mbps * 200.0),
            net_total_mbps: net,
            battery: bat,
            temperatures: vec![],
            temp_cpu_c: val("temp.cpu"),
            temp_gpu_c: val("temp.gpu"),
            fans: vec![],
            fan_rpm: fan,
            diagnostics: vec![],
        };
        for key in STANDARD_METRIC_KEYS {
            if !self.metrics.contains_key(key) {
                raw.diagnostics.clear();
            }
        }
        TelemetrySnapshot::from_raw(raw)
    }
}

#[derive(Clone)]
pub struct CachedCombo {
    pub frames: Vec<TrayFrame>,
    pub images: Vec<Image<'static>>,
}

pub fn get_system_tray_spec() -> (u32, u32, bool) {
    let dpi = get_windows_system_dpi();
    if dpi <= 96 {
        (16, 16, false)
    } else if dpi <= 120 {
        (20, 16, true)
    } else if dpi <= 144 {
        (24, 24, false)
    } else {
        (32, 32, false)
    }
}

#[cfg(windows)]
fn get_windows_system_dpi() -> u32 {
    use windows::Win32::UI::HiDpi::GetDpiForSystem;
    let dpi = unsafe { GetDpiForSystem() };
    if dpi == 0 {
        96
    } else {
        dpi
    }
}

#[cfg(not(windows))]
fn get_windows_system_dpi() -> u32 {
    96
}

fn fallback_rgba_image() -> RgbaImage {
    decode_rgba8_png(FALLBACK_PNG_BYTES).unwrap_or_else(|_| RgbaImage {
        width: 16,
        height: 16,
        rgba: vec![56, 217, 210, 255].repeat(16 * 16),
    })
}

pub fn user_packs_dir() -> PathBuf {
    dirs::data_local_dir()
        .map(|d| d.join("PaceSpirit").join("packs"))
        .unwrap_or_else(|| PathBuf::from("packs"))
}

pub fn discover_pack_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut push_unique = |p: PathBuf| {
        if !roots.iter().any(|existing| existing == &p) {
            roots.push(p);
        }
    };

    // Prioritize writable user packs dir so imported Studio .zip packs override bundled packs
    push_unique(user_packs_dir());

    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            push_unique(exe_dir.join("packs"));
            push_unique(exe_dir.join("..").join("..").join("assets").join("packs"));
            push_unique(exe_dir.join("..").join("..").join("..").join("assets").join("packs"));
            push_unique(exe_dir.join("..").join("..").join("packs"));
            push_unique(exe_dir.join("..").join("..").join("..").join("packs"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        push_unique(cwd.join("assets").join("packs"));
        push_unique(cwd.join("packs"));
    }
    roots
}

pub fn primary_packs_dir() -> PathBuf {
    user_packs_dir()
}

pub struct AppSharedState {
    pub pack: Mutex<LoadedPackV2>,
    pub image_cache: Mutex<HashMap<(String, MoodTintLevel, String), CachedCombo>>,
    pub available_packs: Mutex<Vec<PackSummary>>,
    pub resolver: Mutex<BindingResolver>,
    pub config: Mutex<AppConfig>,
    pub simulation: Mutex<SimulationState>,
    pub bench: BenchConfig,
    pub paused: Mutex<bool>,
    pub active_visual: Mutex<ResolvedVisual>,
    pub frame_index: Mutex<usize>,
    pub snapshot: Mutex<Option<TelemetrySnapshot>>,
    pub last_tooltip: Mutex<String>,
    pub menu_items: Mutex<Option<TrayMenuItems>>,
    pub ui_tx: Mutex<Option<Sender<TrayUiUpdate>>>,
    pub pet_window: Mutex<Option<PetWindowHandle>>,
    pub scene_runtime: Mutex<SceneRuntime>,
    pub last_scene_tick: Mutex<Instant>,
    pub active_composites: Mutex<Vec<String>>,
    pub tray_px: u32,
    pub preferred_src: u32,
    pub needs_pad: bool,
    pub dpi: u32,
}

impl AppSharedState {
    pub fn init(bench: BenchConfig, mut config: AppConfig) -> Self {
        let dpi = get_windows_system_dpi();
        let (tray_px, preferred_src, needs_pad) = get_system_tray_spec();
        let fb = fallback_rgba_image();
        let roots = discover_pack_roots();
        let available_packs = scan_available_packs(&roots);

        let loaded_pack = if let Some(explicit_dir) = &bench.pack_dir {
            load_pack_from_path(explicit_dir, tray_px, preferred_src, needs_pad, fb.clone())
                .unwrap_or_else(|e| {
                    eprintln!(
                        "[PaceSpirit] Failed to load --pack-dir {}: {e}",
                        explicit_dir.display()
                    );
                    build_fallback_pack(tray_px, fb.clone())
                })
        } else if let Some(saved_path) = config
            .active_pack_path
            .as_deref()
            .map(PathBuf::from)
            .filter(|p| p.exists())
        {
            load_pack_from_path(&saved_path, tray_px, preferred_src, needs_pad, fb.clone())
                .unwrap_or_else(|_| {
                    Self::load_first_available(&available_packs, tray_px, preferred_src, needs_pad, fb.clone())
                })
        } else {
            Self::load_first_available(&available_packs, tray_px, preferred_src, needs_pad, fb)
        };

        let is_bench_mode = bench.fixed_visual || bench.info_out.is_some();
        if !is_bench_mode && config.active_pack_path.is_none() && !loaded_pack.is_fallback {
            config.active_pack_id = Some(loaded_pack.manifest.id.clone());
            config.active_pack_path = Some(loaded_pack.pack_path.to_string_lossy().to_string());
        }

        let paused = if bench.fixed_visual {
            bench.paused
        } else {
            config.paused
        };

        let initial_visual = if bench.fixed_visual {
            ResolvedVisual {
                state: bench.state.clone(),
                mood_tint: MoodTintLevel::Normal,
                prop: bench.prop.clone(),
                target_fps: bench.fps,
                speed_multiplier: (bench.fps / 2.0).clamp(0.25, 2.0),
                active_alert_id: None,
                rotation_slot_index: 0,
                rotation_slot_count: 1,
                status_desc: format!("Bench固定: {} + {}", bench.state, bench.prop),
                visual_switched: true,
            }
        } else {
            ResolvedVisual {
                state: "calm".to_string(),
                mood_tint: MoodTintLevel::Normal,
                prop: config.binding_profile.tray_bindings.held_prop.prop.clone(),
                target_fps: 1.5,
                speed_multiplier: 0.75,
                active_alert_id: None,
                rotation_slot_index: 0,
                rotation_slot_count: config.binding_profile.tray_rotation_slots.len().max(1),
                status_desc: "初始化".to_string(),
                visual_switched: true,
            }
        };

        let sim = SimulationState {
            enabled: !is_bench_mode && config.simulation_enabled,
            ..Default::default()
        };

        let resolver = BindingResolver::new(config.binding_profile.clone());

        Self {
            pack: Mutex::new(loaded_pack),
            image_cache: Mutex::new(HashMap::new()),
            available_packs: Mutex::new(available_packs),
            resolver: Mutex::new(resolver),
            config: Mutex::new(config),
            simulation: Mutex::new(sim),
            bench,
            paused: Mutex::new(paused),
            active_visual: Mutex::new(initial_visual),
            frame_index: Mutex::new(0),
            snapshot: Mutex::new(None),
            last_tooltip: Mutex::new(String::new()),
            menu_items: Mutex::new(None),
            ui_tx: Mutex::new(None),
            pet_window: Mutex::new(None),
            scene_runtime: Mutex::new(SceneRuntime::default()),
            last_scene_tick: Mutex::new(Instant::now()),
            active_composites: Mutex::new(Vec::new()),
            tray_px,
            preferred_src,
            needs_pad,
            dpi,
        }
    }

    fn load_first_available(
        available: &[PackSummary],
        target_px: u32,
        preferred_src: u32,
        needs_pad: bool,
        fb: RgbaImage,
    ) -> LoadedPackV2 {
        for summary in available {
            if let Ok(loaded) =
                load_pack_from_path(&summary.path, target_px, preferred_src, needs_pad, fb.clone())
            {
                return loaded;
            }
        }
        build_fallback_pack(target_px, fb)
    }

    pub fn is_bench_mode(&self) -> bool {
        self.bench.fixed_visual || self.bench.info_out.is_some()
    }

    pub fn save_config_if_normal(&self) {
        if self.is_bench_mode() {
            return;
        }
        let cfg = self.config.lock().unwrap().clone();
        let _ = save_app_config(&cfg);
    }

    pub fn get_or_build_combo(
        &self,
        state: &str,
        mood: MoodTintLevel,
        prop: &str,
    ) -> CachedCombo {
        let key = (state.to_string(), mood, prop.to_string());
        let existing = self.image_cache.lock().unwrap().get(&key).cloned();
        if let Some(existing) = existing {
            return existing;
        }

        let frames = {
            let mut pack = self.pack.lock().unwrap();
            pack.cache.get_or_composite(state, mood, prop).to_vec()
        };
        let images: Vec<Image<'static>> = frames
            .iter()
            .map(|f| Image::new_owned(f.rgba.clone(), f.width, f.height))
            .collect();
        let combo = CachedCombo { frames, images };
        self.image_cache.lock().unwrap().insert(key, combo.clone());
        combo
    }

    pub fn current_tray_icon_and_delay(&self, advance: bool) -> (Image<'static>, u64) {
        let vis = self.active_visual.lock().unwrap().clone();
        let combo = self.get_or_build_combo(&vis.state, vis.mood_tint, &vis.prop);
        let len = combo.images.len().max(1);
        let mut idx_guard = self.frame_index.lock().unwrap();
        if advance {
            *idx_guard = (*idx_guard + 1) % len;
        } else {
            *idx_guard %= len;
        }
        let idx = *idx_guard;
        let img = combo.images[idx].clone();
        let delay_ms = if self.bench.fixed_visual {
            (1000.0 / self.bench.fps.max(0.1)).round().max(100.0) as u64
        } else {
            FrameScheduler::effective_delay_ms(&combo.frames, idx, vis.speed_multiplier)
        };
        (img, delay_ms)
    }

    fn send_ui_update(&self, msg: TrayUiUpdate) {
        let tx = self.ui_tx.lock().unwrap().clone();
        if let Some(tx) = tx {
            let _ = tx.send(msg);
        }
    }

    pub fn dispatch_tray_icon(&self, icon: Image<'static>) {
        self.send_ui_update(TrayUiUpdate::SetIcon(icon));
    }

    pub fn dispatch_tray_tooltip(&self, tip: String) {
        self.send_ui_update(TrayUiUpdate::SetTooltip(tip));
    }

    pub fn dispatch_pause_label(&self, label: &'static str) {
        self.send_ui_update(TrayUiUpdate::SetPauseText(label));
    }

    pub fn dispatch_autostart_label(&self, label: &'static str) {
        self.send_ui_update(TrayUiUpdate::SetAutostartText(label));
    }

    pub fn dispatch_pet_toggle_label(&self, label: &'static str) {
        self.send_ui_update(TrayUiUpdate::SetPetToggleText(label));
    }

    pub fn dispatch_pet_lock_label(&self, label: &'static str) {
        self.send_ui_update(TrayUiUpdate::SetPetLockText(label));
    }

    pub fn current_language(&self) -> AppLanguage {
        self.config.lock().unwrap().language
    }

    fn build_tray_menu_labels(
        lang: AppLanguage,
        paused: bool,
        autostart: bool,
        pet_enabled: bool,
        pet_click_through: bool,
    ) -> TrayMenuLabels {
        let s = i18n::strings(lang);
        TrayMenuLabels {
            settings: s.menu_settings,
            pet_toggle: if pet_enabled { s.menu_pet_hide } else { s.menu_pet_show },
            pet_lock: if pet_click_through { s.menu_pet_lock_on } else { s.menu_pet_lock_off },
            pet_reset: s.menu_pet_reset,
            preset_daily: s.menu_preset_daily,
            preset_gaming: s.menu_preset_gaming,
            preset_quiet: s.menu_preset_quiet,
            pause: if paused { s.menu_resume } else { s.menu_pause },
            reload: s.menu_reload,
            autostart: if autostart { s.menu_autostart_on } else { s.menu_autostart_off },
            language: s.menu_language,
            quit: s.menu_quit,
        }
    }

    pub fn refresh_all_tray_texts(&self) {
        let paused = *self.paused.lock().unwrap();
        let (lang, pet_enabled, pet_click_through) = {
            let cfg = self.config.lock().unwrap();
            (cfg.language, cfg.pet.enabled, cfg.pet.click_through)
        };
        let labels = Self::build_tray_menu_labels(
            lang,
            paused,
            is_autostart_enabled(),
            pet_enabled,
            pet_click_through,
        );
        self.send_ui_update(TrayUiUpdate::RefreshAllMenuTexts(labels));
    }

    pub fn format_tooltip(
        &self,
        lang: AppLanguage,
        snap: Option<&TelemetrySnapshot>,
        vis: &ResolvedVisual,
    ) -> String {
        let s = i18n::strings(lang);
        let Some(snap) = snap else {
            return s.tray_init_tooltip.to_string();
        };
        let summary = snap.format_metrics_summary();
        let tail = if self.bench.fixed_visual {
            format!("{} + {} @ {:.1}fps", vis.state, vis.prop, vis.target_fps)
        } else {
            i18n::localize_status_desc(lang, &vis.status_desc)
        };
        format!("{} | {} | {}", s.tray_brand, summary, tail)
    }

    pub fn set_language(&self, app: &AppHandle, lang: AppLanguage) -> AppLanguage {
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.language = lang;
        }
        self.save_config_if_normal();
        self.refresh_all_tray_texts();
        self.send_pet_command(PetWindowCommand::SetLanguage(lang));

        let snap_opt = self.snapshot.lock().unwrap().clone();
        let vis = self.active_visual.lock().unwrap().clone();
        let full_tip = self.format_tooltip(lang, snap_opt.as_ref(), &vis);
        *self.last_tooltip.lock().unwrap() = full_tip.clone();
        self.dispatch_tray_tooltip(full_tip);

        if let Some(win) = app.get_webview_window(SETTINGS_WINDOW_LABEL) {
            let _ = win.set_title(i18n::strings(lang).settings_window_title);
        }
        lang
    }

    pub fn send_pet_command(&self, cmd: PetWindowCommand) {
        let guard = self.pet_window.lock().unwrap();
        if let Some(handle) = guard.as_ref() {
            handle.send(cmd);
        }
    }

    pub fn is_scene_pet_active(&self) -> bool {
        let pet_enabled = self.config.lock().unwrap().pet.enabled;
        if !pet_enabled {
            return false;
        }
        self.pack.lock().unwrap().scene.is_some()
    }

    pub fn save_scene_override(&self, pack_id: String, override_cfg: ScenePackOverride) {
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.scene_overrides.insert(pack_id, override_cfg);
        }
        self.save_config_if_normal();
        self.render_and_dispatch_pet_frame();
    }

    pub fn reset_scene_override(&self, pack_id: &str) {
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.scene_overrides.remove(pack_id);
        }
        self.save_config_if_normal();
        self.render_and_dispatch_pet_frame();
    }

    pub fn render_and_dispatch_pet_frame(&self) {
        let (pet_cfg, all_overrides) = {
            let cfg = self.config.lock().unwrap();
            (cfg.pet.clone(), cfg.scene_overrides.clone())
        };
        if !pet_cfg.enabled {
            return;
        }

        let vis = self.active_visual.lock().unwrap().clone();
        let fidx = *self.frame_index.lock().unwrap();
        let profile = self.resolver.lock().unwrap().profile().clone();
        let snap_opt = self.snapshot.lock().unwrap().clone();

        let (scene_canvas, scene_alert, scene_hot, active_comp) = {
            let mut pack = self.pack.lock().unwrap();
            let pack_id = pack.manifest.id.clone();
            if let Some(ref loaded_scene) = pack.scene {
                let dt_ms = {
                    let mut last = self.last_scene_tick.lock().unwrap();
                    let now = Instant::now();
                    let elapsed = now.duration_since(*last).as_millis() as u64;
                    *last = now;
                    elapsed.clamp(0, 500)
                };
                let ov = all_overrides.get(&pack_id);
                let mut rt = self.scene_runtime.lock().unwrap();
                let res = rt.render_scene(loaded_scene, ov, snap_opt.as_ref(), dt_ms);
                (Some(res.image), res.is_alert, res.is_hot, res.active_composites)
            } else {
                let frames = pack
                    .pet_cache
                    .get_or_composite(&vis.state, vis.mood_tint, &vis.prop);
                let img = if frames.is_empty() {
                    RgbaImage::new_transparent(32, 32)
                } else {
                    let f = &frames[fidx % frames.len()];
                    RgbaImage {
                        width: f.width,
                        height: f.height,
                        rgba: f.rgba.clone(),
                    }
                };
                (Some(img), false, false, Vec::new())
            }
        };

        *self.active_composites.lock().unwrap() = active_comp;

        let Some(canvas_img) = scene_canvas else {
            return;
        };

        let alert_label = vis.active_alert_id.as_deref().and_then(|aid| {
            profile.alerts.iter().find(|a| a.id == aid).map(|rule| {
                match rule.metric.as_str() {
                    "temp.cpu" | "temp.gpu" => "HOT".to_string(),
                    "fan.rpm" => "FAN".to_string(),
                    "cpu.usage" => "CPU!".to_string(),
                    "mem.usage" => "MEM!".to_string(),
                    _ => "ALERT".to_string(),
                }
            })
        });

        let opts = PetRenderOptions {
            sprite_px: pet_cfg.size_px,
            dpi: self.dpi,
            show_metrics: pet_cfg.show_metrics,
            is_alert: scene_alert || vis.active_alert_id.is_some(),
            is_hot: scene_hot || vis.mood_tint == MoodTintLevel::Hot,
            alert_label,
        };
        let chips = select_pet_metrics(snap_opt.as_ref(), &profile, vis.active_alert_id.as_deref());
        let composed = render_pet_canvas(&canvas_img, &opts, &chips);

        self.send_pet_command(PetWindowCommand::UpdateFrame {
            rgba: composed,
            opacity: pet_cfg.opacity,
        });
    }

    pub fn apply_pet_config(&self, next: FloatingPetConfig) -> FloatingPetConfig {
        let normalized = next.normalized();
        let (prev, lang) = {
            let mut cfg = self.config.lock().unwrap();
            let old = cfg.pet.clone();
            cfg.pet = normalized.clone();
            (old, cfg.language)
        };
        self.save_config_if_normal();

        let s = i18n::strings(lang);
        self.dispatch_pet_toggle_label(if normalized.enabled {
            s.menu_pet_hide
        } else {
            s.menu_pet_show
        });
        self.dispatch_pet_lock_label(if normalized.click_through {
            s.menu_pet_lock_on
        } else {
            s.menu_pet_lock_off
        });

        self.send_pet_command(PetWindowCommand::SetMenuState {
            click_through: normalized.click_through,
            show_metrics: normalized.show_metrics,
            size_px: normalized.size_px,
        });

        if prev.click_through != normalized.click_through {
            self.send_pet_command(PetWindowCommand::SetClickThrough(normalized.click_through));
        }

        if normalized.enabled {
            self.render_and_dispatch_pet_frame();
            if !prev.enabled {
                self.send_pet_command(PetWindowCommand::SetVisible(true));
            }
        } else if prev.enabled {
            self.send_pet_command(PetWindowCommand::SetVisible(false));
        }

        normalized
    }

    pub fn reset_pet_position(&self) -> FloatingPetConfig {
        let updated = {
            let mut cfg = self.config.lock().unwrap();
            cfg.pet.x = None;
            cfg.pet.y = None;
            cfg.pet.clone()
        };
        self.save_config_if_normal();
        self.send_pet_command(PetWindowCommand::ResetPosition);
        if updated.enabled {
            self.render_and_dispatch_pet_frame();
        }
        updated
    }

    pub fn update_pet_position(&self, x: i32, y: i32) {
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.pet.x = Some(x);
            cfg.pet.y = Some(y);
        }
        self.save_config_if_normal();
    }

    pub fn apply_telemetry_snapshot(&self, _app: &AppHandle, snap: TelemetrySnapshot, now_ms: u64) {
        if !self.bench.fixed_visual {
            let resolved = self.resolver.lock().unwrap().process_telemetry(&snap, now_ms);
            let switched = resolved.visual_switched;
            *self.active_visual.lock().unwrap() = resolved;
            if switched {
                *self.frame_index.lock().unwrap() = 0;
                let (icon, _) = self.current_tray_icon_and_delay(false);
                self.dispatch_tray_icon(icon);
            }
        }

        let lang = self.current_language();
        let vis = self.active_visual.lock().unwrap().clone();
        let full_tip = self.format_tooltip(lang, Some(&snap), &vis);
        *self.snapshot.lock().unwrap() = Some(snap);

        let changed = {
            let mut prev = self.last_tooltip.lock().unwrap();
            if *prev != full_tip {
                *prev = full_tip.clone();
                true
            } else {
                false
            }
        };
        if changed {
            self.dispatch_tray_tooltip(full_tip);
        }
        self.render_and_dispatch_pet_frame();
    }

    pub fn write_bench_info(&self, app: &AppHandle, window_open_override: Option<bool>) {
        let Some(path) = &self.bench.info_out else {
            return;
        };
        let (pack_id, pack_name, pack_path, is_fallback, has_scene, tray_px, loaded_raw_frames, precomposited_count) = {
            let pack = self.pack.lock().unwrap();
            (
                pack.manifest.id.clone(),
                pack.manifest.name.clone(),
                pack.pack_path.to_string_lossy().to_string(),
                pack.is_fallback,
                pack.scene.is_some(),
                pack.cache.target_px(),
                pack.loaded_raw_frames,
                pack.cache.cached_combo_count(),
            )
        };
        let (fps, state, prop) = {
            let vis = self.active_visual.lock().unwrap();
            (vis.target_fps, vis.state.clone(), vis.prop.clone())
        };
        let paused = *self.paused.lock().unwrap();
        let telemetry_summary = self
            .snapshot
            .lock()
            .unwrap()
            .as_ref()
            .map(|s| s.format_metrics_summary())
            .unwrap_or_else(|| "initializing".to_string());
        let window_open = window_open_override
            .unwrap_or_else(|| app.get_webview_window(SETTINGS_WINDOW_LABEL).is_some());

        let payload = BenchInfoPayload {
            pack_id,
            pack_name,
            pack_path,
            is_fallback,
            has_scene,
            fps,
            paused,
            state,
            prop,
            tray_px,
            loaded_raw_frames,
            precomposited_count,
            window_open,
            telemetry_summary,
        };

        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        if let Ok(json) = serde_json::to_string_pretty(&payload) {
            let _ = fs::write(path, json);
        }
    }

    pub fn rescan_and_reload(&self, app: &AppHandle, target_pack_path: Option<&Path>) -> Result<PackSummary, String> {
        let roots = discover_pack_roots();
        let scanned = scan_available_packs(&roots);
        *self.available_packs.lock().unwrap() = scanned.clone();

        let fb = fallback_rgba_image();
        let desired_path: Option<PathBuf> = target_pack_path
            .map(Path::to_path_buf)
            .or_else(|| {
                let cur = self.pack.lock().unwrap().pack_path.clone();
                if cur.exists() {
                    Some(cur)
                } else {
                    scanned.first().map(|s| s.path.clone())
                }
            })
            .or_else(|| self.bench.pack_dir.clone());

        let loaded = match desired_path {
            Some(ref p) => load_pack_from_path(
                p,
                self.tray_px,
                self.preferred_src,
                self.needs_pad,
                fb.clone(),
            )?,
            None => build_fallback_pack(self.tray_px, fb),
        };

        let has_scene = loaded.scene.is_some();
        let summary = PackSummary {
            id: loaded.manifest.id.clone(),
            name: loaded.manifest.name.clone(),
            author: loaded.manifest.author.clone(),
            schema_version: loaded.manifest.schema_version,
            source_kind: loaded.source_kind.clone(),
            path: loaded.pack_path.clone(),
            has_pet: loaded.manifest.capabilities.has_pet || has_scene,
            has_scene,
        };

        *self.pack.lock().unwrap() = loaded;
        self.image_cache.lock().unwrap().clear();
        *self.frame_index.lock().unwrap() = 0;
        self.scene_runtime.lock().unwrap().reset();

        {
            let mut cfg = self.config.lock().unwrap();
            cfg.active_pack_id = Some(summary.id.clone());
            cfg.active_pack_path = Some(summary.path.to_string_lossy().to_string());
        }
        self.save_config_if_normal();

        let (icon, _) = self.current_tray_icon_and_delay(false);
        self.dispatch_tray_icon(icon);
        self.render_and_dispatch_pet_frame();
        self.write_bench_info(app, None);
        Ok(summary)
    }

    pub fn apply_binding_profile(&self, app: &AppHandle, profile: BindingProfile) {
        self.resolver.lock().unwrap().set_profile(profile.clone());
        self.config.lock().unwrap().binding_profile = profile;
        self.save_config_if_normal();

        let snap_opt = self.snapshot.lock().unwrap().clone();
        if let Some(snap) = snap_opt {
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            self.apply_telemetry_snapshot(app, snap, now_ms);
        } else {
            self.render_and_dispatch_pet_frame();
        }
    }

    pub fn toggle_pause(&self, app: &AppHandle) -> bool {
        let next = {
            let mut paused = self.paused.lock().unwrap();
            *paused = !*paused;
            *paused
        };
        let lang = {
            let mut cfg = self.config.lock().unwrap();
            cfg.paused = next;
            cfg.language
        };
        self.save_config_if_normal();

        let s = i18n::strings(lang);
        let label = if next { s.menu_resume } else { s.menu_pause };
        self.dispatch_pause_label(label);
        self.write_bench_info(app, None);
        next
    }

    pub fn apply_current_pack_default_bindings(&self, app: &AppHandle) -> Result<BindingProfile, String> {
        let maybe_profile = {
            let pack = self.pack.lock().unwrap();
            pack.manifest.default_bindings.clone()
        };
        let s = i18n::strings(self.current_language());
        let profile = maybe_profile.ok_or_else(|| s.err_no_default_bindings.to_string())?;
        self.apply_binding_profile(app, profile.clone());
        Ok(profile)
    }

    pub fn sync_autostart_menu(&self, enabled: bool) {
        let s = i18n::strings(self.current_language());
        let label = if enabled {
            s.menu_autostart_on
        } else {
            s.menu_autostart_off
        };
        self.dispatch_autostart_label(label);
    }

    pub fn channel_states(&self) -> BTreeMap<String, HysteresisChannel> {
        self.resolver.lock().unwrap().channel_states().clone()
    }
}

pub fn start_tray_ui_worker(app: AppHandle, shared: Arc<AppSharedState>) {
    let (tx, rx) = mpsc::channel::<TrayUiUpdate>();
    *shared.ui_tx.lock().unwrap() = Some(tx);

    let _ = thread::Builder::new()
        .name("tray-ui-worker".to_string())
        .spawn(move || {
            while let Ok(msg) = rx.recv() {
                match msg {
                    TrayUiUpdate::SetIcon(icon) => {
                        if let Some(tray) = app.tray_by_id(MAIN_TRAY_ID) {
                            let _ = tray.set_icon(Some(icon));
                        }
                    }
                    TrayUiUpdate::SetTooltip(tip) => {
                        if let Some(tray) = app.tray_by_id(MAIN_TRAY_ID) {
                            let _ = tray.set_tooltip(Some(&tip));
                        }
                    }
                    TrayUiUpdate::SetPauseText(label) => {
                        let item = shared.menu_items.lock().unwrap().as_ref().map(|m| m.pause.clone());
                        if let Some(it) = item {
                            let _ = it.set_text(label);
                        }
                    }
                    TrayUiUpdate::SetAutostartText(label) => {
                        let item = shared.menu_items.lock().unwrap().as_ref().map(|m| m.autostart.clone());
                        if let Some(it) = item {
                            let _ = it.set_text(label);
                        }
                    }
                    TrayUiUpdate::SetPetToggleText(label) => {
                        let item = shared.menu_items.lock().unwrap().as_ref().map(|m| m.pet_toggle.clone());
                        if let Some(it) = item {
                            let _ = it.set_text(label);
                        }
                    }
                    TrayUiUpdate::SetPetLockText(label) => {
                        let item = shared.menu_items.lock().unwrap().as_ref().map(|m| m.pet_lock.clone());
                        if let Some(it) = item {
                            let _ = it.set_text(label);
                        }
                    }
                    TrayUiUpdate::RefreshAllMenuTexts(labels) => {
                        let items = shared.menu_items.lock().unwrap().clone();
                        if let Some(m) = items {
                            let _ = m.settings.set_text(labels.settings);
                            let _ = m.pet_toggle.set_text(labels.pet_toggle);
                            let _ = m.pet_lock.set_text(labels.pet_lock);
                            let _ = m.pet_reset.set_text(labels.pet_reset);
                            let _ = m.preset_daily.set_text(labels.preset_daily);
                            let _ = m.preset_gaming.set_text(labels.preset_gaming);
                            let _ = m.preset_quiet.set_text(labels.preset_quiet);
                            let _ = m.pause.set_text(labels.pause);
                            let _ = m.reload.set_text(labels.reload);
                            let _ = m.autostart.set_text(labels.autostart);
                            let _ = m.language.set_text(labels.language);
                            let _ = m.quit.set_text(labels.quit);
                        }
                    }
                }
            }
        });
}

pub fn open_settings_window(app: &AppHandle, shared: &Arc<AppSharedState>) {
    let title = i18n::strings(shared.current_language()).settings_window_title;
    if let Some(win) = app.get_webview_window(SETTINGS_WINDOW_LABEL) {
        let _ = win.set_title(title);
        let _ = win.show();
        let _ = win.set_focus();
        shared.write_bench_info(app, Some(true));
        return;
    }

    let build_res = WebviewWindowBuilder::new(
        app,
        SETTINGS_WINDOW_LABEL,
        WebviewUrl::App("index.html".into()),
    )
    .title(title)
    .inner_size(860.0, 650.0)
    .min_inner_size(680.0, 520.0)
    .resizable(true)
    .build();

    if let Err(err) = build_res {
        eprintln!("[PaceSpirit] Failed to build settings window: {err}");
    } else {
        shared.write_bench_info(app, Some(true));
    }
}

pub fn close_settings_window(app: &AppHandle, _shared: &Arc<AppSharedState>) {
    if let Some(win) = app.get_webview_window(SETTINGS_WINDOW_LABEL) {
        let _ = win.destroy();
    }
}

pub fn build_tray(app: &AppHandle, shared: Arc<AppSharedState>) -> tauri::Result<()> {
    let paused = *shared.paused.lock().unwrap();
    let (lang, pet_cfg) = {
        let cfg = shared.config.lock().unwrap();
        (cfg.language, cfg.pet.clone())
    };
    let labels = AppSharedState::build_tray_menu_labels(
        lang,
        paused,
        is_autostart_enabled(),
        pet_cfg.enabled,
        pet_cfg.click_through,
    );
    let init_tooltip = i18n::strings(lang).tray_init_tooltip;

    let item_settings = MenuItem::with_id(app, "settings", labels.settings, true, None::<&str>)?;
    let item_pet_toggle =
        MenuItem::with_id(app, "toggle_pet_visible", labels.pet_toggle, true, None::<&str>)?;
    let item_pet_lock =
        MenuItem::with_id(app, "toggle_pet_lock", labels.pet_lock, true, None::<&str>)?;
    let item_pet_reset =
        MenuItem::with_id(app, "reset_pet_pos", labels.pet_reset, true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let item_preset_daily =
        MenuItem::with_id(app, "preset:daily_balanced", labels.preset_daily, true, None::<&str>)?;
    let item_preset_gaming =
        MenuItem::with_id(app, "preset:gaming_ai", labels.preset_gaming, true, None::<&str>)?;
    let item_preset_quiet =
        MenuItem::with_id(app, "preset:quiet_office", labels.preset_quiet, true, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let item_pause = MenuItem::with_id(app, "toggle_pause", labels.pause, true, None::<&str>)?;
    let item_reload = MenuItem::with_id(app, "reload_packs", labels.reload, true, None::<&str>)?;
    let item_autostart =
        MenuItem::with_id(app, "toggle_autostart", labels.autostart, true, None::<&str>)?;
    let item_language =
        MenuItem::with_id(app, "toggle_language", labels.language, true, None::<&str>)?;
    let item_quit = MenuItem::with_id(app, "quit", labels.quit, true, None::<&str>)?;

    *shared.menu_items.lock().unwrap() = Some(TrayMenuItems {
        settings: item_settings.clone(),
        pet_toggle: item_pet_toggle.clone(),
        pet_lock: item_pet_lock.clone(),
        pet_reset: item_pet_reset.clone(),
        preset_daily: item_preset_daily.clone(),
        preset_gaming: item_preset_gaming.clone(),
        preset_quiet: item_preset_quiet.clone(),
        pause: item_pause.clone(),
        reload: item_reload.clone(),
        autostart: item_autostart.clone(),
        language: item_language.clone(),
        quit: item_quit.clone(),
    });

    let menu = Menu::with_items(
        app,
        &[
            &item_settings,
            &item_pet_toggle,
            &item_pet_lock,
            &item_pet_reset,
            &sep1,
            &item_preset_daily,
            &item_preset_gaming,
            &item_preset_quiet,
            &sep2,
            &item_pause,
            &item_reload,
            &item_autostart,
            &item_language,
            &item_quit,
        ],
    )?;

    let (initial_icon, _) = shared.current_tray_icon_and_delay(false);

    let shared_menu = Arc::clone(&shared);
    let shared_click = Arc::clone(&shared);

    TrayIconBuilder::with_id(MAIN_TRAY_ID)
        .icon(initial_icon)
        .tooltip(init_tooltip)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| {
            let id = event.id().as_ref();
            if id == "settings" {
                open_settings_window(app, &shared_menu);
            } else if id == "toggle_pet_visible" {
                let mut cur = shared_menu.config.lock().unwrap().pet.clone();
                cur.enabled = !cur.enabled;
                shared_menu.apply_pet_config(cur);
            } else if id == "toggle_pet_lock" {
                let mut cur = shared_menu.config.lock().unwrap().pet.clone();
                cur.click_through = !cur.click_through;
                shared_menu.apply_pet_config(cur);
            } else if id == "reset_pet_pos" {
                shared_menu.reset_pet_position();
            } else if let Some(preset_id) = id.strip_prefix("preset:") {
                if let Some(profile) = preset_by_id(preset_id) {
                    shared_menu.apply_binding_profile(app, profile);
                }
            } else if id == "toggle_pause" {
                shared_menu.toggle_pause(app);
            } else if id == "reload_packs" {
                let _ = shared_menu.rescan_and_reload(app, None);
            } else if id == "toggle_autostart" {
                let target = !is_autostart_enabled();
                if let Ok(actual) = set_autostart_enabled(target) {
                    shared_menu.sync_autostart_menu(actual);
                }
            } else if id == "toggle_language" {
                let next = shared_menu.current_language().toggle();
                shared_menu.set_language(app, next);
            } else if id == "quit" {
                shared_menu.send_pet_command(PetWindowCommand::Shutdown);
                app.exit(0);
            }
        })
        .on_tray_icon_event(move |tray, event| {
            if let TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } = event
            {
                open_settings_window(tray.app_handle(), &shared_click);
            }
        })
        .build(app)?;

    Ok(())
}
