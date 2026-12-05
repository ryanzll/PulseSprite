use crate::config::{save_app_config, AppConfig, FloatingPetConfig, MetricScalesConfig, SensorSourcePreference};
use crate::i18n::{self, AppLanguage};
use crate::pet_window::{PetWindowCommand, PetWindowHandle};
use crate::sensor_helper::{
    is_external_snapshot_active, stop_sensor_helper, SensorPromptKind, SensorRuntimeStatus,
    SensorRuntimeTracker,
};
use pulsesprite_core::{
    apply_warning_badge, build_fallback_pack, collect_bound_metrics_for_tray, unavailable_bound_metrics,
    UnavailableMetric, UnavailablePolicy, decode_rgba8_png, load_pack_from_path, render_pet_canvas,
    scan_available_packs, select_pet_metrics, BindingProfile, BindingResolver, FillStyle,
    HysteresisChannel, LoadedPackV2, MoodTintLevel, PackSummary, PetRenderOptions,
    ResolvedVisual, RgbaImage, ScenePackOverride, SceneRuntime, TrayFrame, TrayFrameClock,
    tint_and_fill_body, STATE_STATIC_PREFIX,
};
use pulsesprite_telemetry::{
    probe_external_sensor_server, RawTelemetrySample, SensorBridgeConfig, TelemetrySnapshot,
    STANDARD_METRIC_KEYS,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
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
use tauri_plugin_notification::NotificationExt;

/// `PULSESPRITE_TRAY_TRACE=1` logs the tray and desktop-sprite frame index of the tray layer.
fn trace_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("PULSESPRITE_TRAY_TRACE").is_some())
}

fn trace_clock_ms() -> u128 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis()
}

pub const MAIN_TRAY_ID: &str = "main-tray";
pub const SETTINGS_WINDOW_LABEL: &str = "settings";
const FALLBACK_PNG_BYTES: &[u8] = include_bytes!("../icons/32x32.png");

#[derive(Clone)]
pub struct TrayMenuLabels {
    pub settings: &'static str,
    pub pet_toggle: &'static str,
    pub pet_lock: &'static str,
    pub pause: &'static str,
    pub quit: &'static str,
}

#[derive(Clone)]
pub struct TrayMenuItems {
    pub menu: Menu<Wry>,
    pub unavailable: MenuItem<Wry>,
    pub settings: MenuItem<Wry>,
    pub pet_toggle: MenuItem<Wry>,
    pub pet_lock: MenuItem<Wry>,
    pub pause: MenuItem<Wry>,
    pub quit: MenuItem<Wry>,
}

pub enum TrayUiUpdate {
    SetIcon(Image<'static>),
    SetTooltip(String),
    /// `Some(text)` shows the warning item at the top of the menu; `None` removes it.
    SetUnavailableMenu(Option<String>),
    SetPauseText(&'static str),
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
    pub dev_mode: bool,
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
    pub unavailable_bound: Vec<String>,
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
            ("fan.cpu", 1600.0, false),
            ("fan.sys", 1200.0, false),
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
        let fan_cpu = val("fan.cpu").map(|(rpm, src)| (rpm.max(0.0).round() as u32, src));
        let fan_sys = val("fan.sys").map(|(rpm, src)| (rpm.max(0.0).round() as u32, src));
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
            fan_cpu_rpm: fan_cpu,
            fan_sys_rpm: fan_sys,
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
    // macOS scales menu-bar images to ~18pt tall; 32px source stays crisp on Retina displays.
    #[cfg(target_os = "macos")]
    {
        return (32, 32, false);
    }
    #[cfg(not(target_os = "macos"))]
    {
        windows_tray_spec()
    }
}

#[cfg(not(target_os = "macos"))]
fn windows_tray_spec() -> (u32, u32, bool) {
    let dpi = get_windows_system_dpi();
    if dpi <= 96 {
        (16, 16, false)
    } else if dpi <= 120 {
        (20, 24, false)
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
        .map(|d| d.join("PulseSprite").join("packs"))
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
            // macOS .app bundle: PulseSprite.app/Contents/{MacOS,Resources}
            push_unique(exe_dir.join("..").join("Resources").join("packs"));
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
    pub image_cache:
        Mutex<HashMap<(String, MoodTintLevel, String, u8, FillStyle, u8, String), CachedCombo>>,
    pub available_packs: Mutex<Vec<PackSummary>>,
    pub resolver: Mutex<BindingResolver>,
    pub config: Mutex<AppConfig>,
    pub simulation: Mutex<SimulationState>,
    pub bench: BenchConfig,
    pub paused: Mutex<bool>,
    pub active_visual: Mutex<ResolvedVisual>,
    pub frame_index: Mutex<usize>,
    /// Time-based tray animation phase (see `TrayFrameClock`) and the time of its last tick.
    pub tray_clock: Mutex<(TrayFrameClock, Option<Instant>)>,
    pub snapshot: Mutex<Option<TelemetrySnapshot>>,
    pub last_real_snapshot: Mutex<Option<TelemetrySnapshot>>,
    pub last_pet_frame: Mutex<Option<RgbaImage>>,
    pub last_tooltip: Mutex<String>,
    pub menu_items: Mutex<Option<TrayMenuItems>>,
    pub ui_tx: Mutex<Option<Sender<TrayUiUpdate>>>,
    pub pet_window: Mutex<Option<PetWindowHandle>>,
    pub scene_runtime: Mutex<SceneRuntime>,
    /// Frame shown by each tray layer at the last tray update (`None` = layer not drawn).
    pub scene_tray_picks: Mutex<Vec<Option<usize>>>,
    pub last_scene_tick: Mutex<Instant>,
    pub active_composites: Mutex<Vec<String>>,
    pub sensor_tracker: Mutex<SensorRuntimeTracker>,
    /// Bound metrics that are currently unreadable (drives badge, menu item, tooltip, notification).
    pub unavailable: Mutex<Vec<UnavailableMetric>>,
    /// Metric keys already announced via a system notification.
    pub notified_unavailable: Mutex<BTreeSet<String>>,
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
                        "[PulseSprite] Failed to load --pack-dir {}: {e}",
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
                fill_style: FillStyle::Backdrop,
                fill_level: if bench.prop == "none" || bench.prop == "builtin:none" {
                    0
                } else {
                    4
                },
                fill_ratio: 0.5,
                fill_color: "#36d7cf".to_string(),
                target_fps: bench.fps,
                status_desc: format!("Bench固定: {}", bench.state),
                visual_switched: true,
                tint_color: None,
                tint_strength: 0.0,
                body_unavailable: false,
                fill_unavailable: false,
            }
        } else {
            ResolvedVisual {
                state: "calm".to_string(),
                mood_tint: MoodTintLevel::Normal,
                tint_color: None,
                tint_strength: 0.0,
                fill_style: config.binding_profile.tray_bindings.fill_gauge.style,
                fill_level: 0,
                fill_ratio: 0.0,
                fill_color: config.binding_profile.tray_bindings.fill_gauge.color.clone(),
                target_fps: 1.4,
                status_desc: "初始化".to_string(),
                visual_switched: true,
                body_unavailable: false,
                fill_unavailable: false,
            }
        };

        let sim = SimulationState {
            enabled: false,
            ..Default::default()
        };

        let mut resolver = BindingResolver::new(config.binding_profile.clone());
        resolver.set_policy(config.unavailable_policy);
        let mut scene_runtime = SceneRuntime::default();
        scene_runtime.set_policy(config.unavailable_policy);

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
            tray_clock: Mutex::new((TrayFrameClock::default(), None)),
            snapshot: Mutex::new(None),
            last_real_snapshot: Mutex::new(None),
            last_pet_frame: Mutex::new(None),
            last_tooltip: Mutex::new(String::new()),
            menu_items: Mutex::new(None),
            ui_tx: Mutex::new(None),
            pet_window: Mutex::new(None),
            scene_runtime: Mutex::new(scene_runtime),
            scene_tray_picks: Mutex::new(Vec::new()),
            last_scene_tick: Mutex::new(Instant::now()),
            active_composites: Mutex::new(Vec::new()),
            sensor_tracker: Mutex::new(SensorRuntimeTracker::default()),
            unavailable: Mutex::new(Vec::new()),
            notified_unavailable: Mutex::new(BTreeSet::new()),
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

    #[allow(clippy::too_many_arguments)]
    pub fn get_or_build_combo(
        &self,
        state: &str,
        mood: MoodTintLevel,
        tint_color: Option<&str>,
        tint_strength_pct: u8,
        fill_style: FillStyle,
        fill_level: u8,
        fill_color: &str,
    ) -> CachedCombo {
        let clamped_level = if fill_style == FillStyle::None {
            0
        } else {
            fill_level.min(8)
        };
        let norm_color = if fill_style == FillStyle::None {
            String::new()
        } else {
            pulsesprite_core::normalize_hex_color(fill_color)
        };
        let (custom_hex, custom_pct) =
            if let Some(hex) = tint_color.filter(|_| tint_strength_pct > 0) {
                (
                    pulsesprite_core::normalize_hex_color(hex),
                    tint_strength_pct.min(100),
                )
            } else {
                (String::new(), 0)
            };
        let key = (
            state.to_string(),
            mood,
            custom_hex.clone(),
            custom_pct,
            fill_style,
            clamped_level,
            norm_color.clone(),
        );
        let existing = self.image_cache.lock().unwrap().get(&key).cloned();
        if let Some(existing) = existing {
            return existing;
        }

        let frames = {
            let mut pack = self.pack.lock().unwrap();
            pack.cache
                .get_or_composite_tinted(
                    state,
                    mood,
                    if custom_hex.is_empty() {
                        None
                    } else {
                        Some(custom_hex.as_str())
                    },
                    custom_pct,
                    fill_style,
                    clamped_level,
                    &norm_color,
                )
                .to_vec()
        };
        let images: Vec<Image<'static>> = frames
            .iter()
            .map(|f| Image::new_owned(f.rgba.clone(), f.width, f.height))
            .collect();
        let combo = CachedCombo { frames, images };
        self.image_cache.lock().unwrap().insert(key, combo.clone());
        combo
    }

    /// The pack defines tray layers (animated tray body). Otherwise the tray is the app icon.
    pub fn scene_tray_active(&self) -> bool {
        self.pack.lock().unwrap().tray.is_some()
    }

    fn current_combo(&self) -> (ResolvedVisual, CachedCombo) {
        let vis = self.active_visual.lock().unwrap().clone();
        let strength_pct = (vis.tint_strength * 100.0).round().clamp(0.0, 100.0) as u8;
        let combo = self.get_or_build_combo(
            &vis.state,
            vis.mood_tint,
            vis.tint_color.as_deref(),
            strength_pct,
            vis.fill_style,
            vis.fill_level,
            &vis.fill_color,
        );
        (vis, combo)
    }

    fn render_tray_frame(&self, combo: &CachedCombo, idx: usize) -> Image<'static> {
        if self.unavailable.lock().unwrap().is_empty() {
            combo.images[idx].clone()
        } else {
            let f = &combo.frames[idx];
            let badged = apply_warning_badge(&RgbaImage {
                width: f.width,
                height: f.height,
                rgba: f.rgba.clone(),
            });
            Image::new_owned(badged.rgba, badged.width, badged.height)
        }
    }

    /// The tray icon for the current frame index (no animation advance).
    pub fn current_tray_icon(&self) -> Image<'static> {
        if self.scene_tray_active() {
            let picks = self.scene_tray_picks.lock().unwrap().clone();
            return self.render_scene_tray(&picks);
        }
        let (_, combo) = self.current_combo();
        let len = combo.images.len().max(1);
        let mut idx_guard = self.frame_index.lock().unwrap();
        *idx_guard %= len;
        self.render_tray_frame(&combo, *idx_guard)
    }

    /// Advances the tray animation by the wall-clock time since the previous tick.
    /// Frames are chosen from elapsed time x target fps; returns the new icon only when the
    /// frame index actually changed.
    pub fn tick_tray_icon(&self) -> Option<Image<'static>> {
        if self.scene_tray_active() {
            return self.tick_scene_tray_icon();
        }
        let (vis, combo) = self.current_combo();
        let len = combo.images.len().max(1);
        // The static unavailable policy stays frozen on frame 0.
        let fps = if vis.state.starts_with(STATE_STATIC_PREFIX) {
            0.0
        } else if self.bench.fixed_visual {
            self.bench.fps
        } else {
            vis.target_fps
        };
        let idx = {
            let mut guard = self.tray_clock.lock().unwrap();
            let now = Instant::now();
            // Clamp so a long pause / sleep does not fast-forward the animation.
            let dt_ms = guard
                .1
                .map(|t| now.duration_since(t).as_secs_f64() * 1000.0)
                .unwrap_or(0.0)
                .min(500.0);
            guard.1 = Some(now);
            if fps <= 0.0 {
                guard.0.reset();
            }
            guard.0.advance(dt_ms, fps, len)
        };
        let mut idx_guard = self.frame_index.lock().unwrap();
        if *idx_guard == idx {
            return None;
        }
        *idx_guard = idx;
        drop(idx_guard);
        Some(self.render_tray_frame(&combo, idx))
    }

    /// Moves the shared scene clock to now. The desktop sprite and the scene-driven tray both read
    /// frames from the same clock, so they stay in lockstep and the clock keeps running when the
    /// desktop sprite window is off. Paused time is not counted.
    fn advance_scene_clock(&self) {
        let paused = *self.paused.lock().unwrap();
        let now = Instant::now();
        let dt_ms = {
            let mut last = self.last_scene_tick.lock().unwrap();
            let dt = now.duration_since(*last).as_secs_f64() * 1000.0;
            *last = now;
            dt.clamp(0.0, 500.0)
        };
        if !paused {
            self.scene_runtime.lock().unwrap().advance_clock(dt_ms);
        }
    }

    /// Frame of every tray layer, or `None` when the pack has no tray layers.
    fn scene_tray_frames(&self) -> Option<Vec<Option<usize>>> {
        let pack = self.pack.lock().unwrap();
        let tray = pack.tray.as_ref()?;
        let overrides = self
            .config
            .lock()
            .unwrap()
            .scene_overrides
            .get(&pack.manifest.id)
            .cloned();
        let snap = self.snapshot.lock().unwrap().clone();
        let mut rt = self.scene_runtime.lock().unwrap();
        Some(rt.tray_layer_frames(tray, overrides.as_ref(), snap.as_ref()))
    }

    /// Composes the tray layers showing `picks`, applies the tray overlays (mood tint, fill gauge)
    /// and the unavailable-metric badge.
    fn render_scene_tray(&self, picks: &[Option<usize>]) -> Image<'static> {
        let img = self.render_scene_tray_rgba(picks);
        Image::new_owned(img.rgba, img.width, img.height)
    }

    fn render_scene_tray_rgba(&self, picks: &[Option<usize>]) -> RgbaImage {
        let vis = self.active_visual.lock().unwrap().clone();
        let strength_pct = (vis.tint_strength * 100.0).round().clamp(0.0, 100.0) as u8;
        let mut pack = self.pack.lock().unwrap();
        let Some(tray) = pack.tray.as_mut() else {
            return RgbaImage::new_transparent(1, 1);
        };
        let body = tray.composer.compose(picks).clone();
        let phase = picks.iter().flatten().next().copied().unwrap_or(0);
        let mut img = tint_and_fill_body(
            &body,
            vis.mood_tint,
            vis.tint_color.as_deref(),
            strength_pct,
            vis.fill_style,
            vis.fill_level,
            &vis.fill_color,
            phase,
        );
        if !self.unavailable.lock().unwrap().is_empty() {
            img = apply_warning_badge(&img);
        }
        img
    }

    /// The icon the tray currently shows (same composition as the real tray icon).
    pub fn current_tray_rgba(&self) -> RgbaImage {
        if self.scene_tray_active() {
            let picks = self.scene_tray_picks.lock().unwrap().clone();
            return self.render_scene_tray_rgba(&picks);
        }
        let (_, combo) = self.current_combo();
        let idx = *self.frame_index.lock().unwrap() % combo.frames.len().max(1);
        let f = &combo.frames[idx];
        let img = RgbaImage { width: f.width, height: f.height, rgba: f.rgba.clone() };
        if self.unavailable.lock().unwrap().is_empty() {
            img
        } else {
            apply_warning_badge(&img)
        }
    }

    fn tick_scene_tray_icon(&self) -> Option<Image<'static>> {
        self.advance_scene_clock();
        let picks = self.scene_tray_frames()?;
        if trace_enabled() {
            let vis = self.active_visual.lock().unwrap();
            eprintln!(
                "[tray-trace] t={}ms tray={:?} mood={:?} tint={:?}@{:.2} fill={:?}/{}",
                trace_clock_ms(),
                picks,
                vis.mood_tint,
                vis.tint_color,
                vis.tint_strength,
                vis.fill_style,
                vis.fill_level
            );
        }
        {
            let mut last = self.scene_tray_picks.lock().unwrap();
            if *last == picks {
                return None;
            }
            *last = picks.clone();
        }
        Some(self.render_scene_tray(&picks))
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
        pet_enabled: bool,
        pet_click_through: bool,
    ) -> TrayMenuLabels {
        let s = i18n::strings(lang);
        TrayMenuLabels {
            settings: s.menu_settings,
            pet_toggle: if pet_enabled { s.menu_pet_hide } else { s.menu_pet_show },
            pet_lock: if pet_click_through { s.menu_pet_lock_on } else { s.menu_pet_lock_off },
            pause: if paused { s.menu_resume } else { s.menu_pause },
            quit: s.menu_quit,
        }
    }

    pub fn refresh_all_tray_texts(&self) {
        let paused = *self.paused.lock().unwrap();
        let (lang, pet_enabled, pet_click_through) = {
            let cfg = self.config.lock().unwrap();
            (cfg.language, cfg.pet.enabled, cfg.pet.click_through)
        };
        let labels = Self::build_tray_menu_labels(lang, paused, pet_enabled, pet_click_through);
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
            format!("{} + {:?}@{}/8 @ {:.1}fps", vis.state, vis.fill_style, vis.fill_level, vis.target_fps)
        } else {
            i18n::localize_status_desc(lang, &vis.status_desc)
        };
        let mut tip = format!("{} | {} | {}", s.tray_brand, summary, tail);
        let un = self.unavailable.lock().unwrap();
        if !un.is_empty() {
            let names: Vec<String> = un
                .iter()
                .map(|u| i18n::metric_label(lang, &u.metric))
                .collect();
            tip.push_str(&format!(" | ⚠ {}: {}", s.tooltip_unavailable, names.join(", ")));
        }
        tip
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

    pub fn record_real_snapshot(&self, snap: TelemetrySnapshot) {
        *self.last_real_snapshot.lock().unwrap() = Some(snap);
    }

    pub fn current_bridge_config(&self) -> SensorBridgeConfig {
        let cfg = self.config.lock().unwrap().sensor_source.clone();
        self.sensor_tracker.lock().unwrap().build_bridge_config(&cfg)
    }

    pub fn current_sensor_status(&self) -> SensorRuntimeStatus {
        let cfg = self.config.lock().unwrap().sensor_source.clone();
        self.sensor_tracker.lock().unwrap().to_status(&cfg)
    }

    pub fn reprobe_sensor_sources(&self) -> SensorRuntimeStatus {
        let ext_port = self.config.lock().unwrap().sensor_source.external_http_port;
        let ext_name = probe_external_sensor_server(ext_port);
        {
            let mut t = self.sensor_tracker.lock().unwrap();
            t.last_external_online = ext_name.is_some();
            t.last_external_name = ext_name.clone();
            if ext_name.is_some() {
                t.session_had_external = true;
                t.external_miss_streak = 0;
                t.disconnected_dismissed_this_session = false;
                if matches!(
                    t.pending_prompt,
                    Some(SensorPromptKind::StartupNoServer | SensorPromptKind::ExternalDisconnected)
                ) {
                    t.pending_prompt = None;
                }
            }
        }
        self.current_sensor_status()
    }

    pub fn handle_real_telemetry_tick(
        &self,
        app: &AppHandle,
        shared_arc: &Arc<AppSharedState>,
        snap: &TelemetrySnapshot,
    ) {
        let (check_disconnect, ext_port) = {
            let cfg = self.config.lock().unwrap().sensor_source.clone();
            let mut t = self.sensor_tracker.lock().unwrap();
            t.update_from_snapshot(snap);
            let mut should_check = false;
            if !is_external_snapshot_active(snap)
                && t.session_had_external
                && !t.helper_enabled_this_session
                && !t.disconnected_dismissed_this_session
                && cfg.preference != SensorSourcePreference::Disabled
                && cfg.preference != SensorSourcePreference::BuiltinPawnIo
            {
                t.external_miss_streak = t.external_miss_streak.saturating_add(1);
                if t.external_miss_streak >= 15 && t.pending_prompt.is_none() {
                    should_check = true;
                }
            }
            (should_check, cfg.external_http_port)
        };

        if check_disconnect {
            if let Some(ext_name) = probe_external_sensor_server(ext_port) {
                let mut t = self.sensor_tracker.lock().unwrap();
                t.last_external_online = true;
                t.last_external_name = Some(ext_name);
                t.external_miss_streak = 0;
            } else {
                {
                    let mut t = self.sensor_tracker.lock().unwrap();
                    t.last_external_online = false;
                    t.last_external_name = None;
                    t.pending_prompt = Some(SensorPromptKind::ExternalDisconnected);
                }
                let app_h = app.clone();
                let sh = Arc::clone(shared_arc);
                let _ = app.run_on_main_thread(move || {
                    open_settings_window(&app_h, &sh);
                });
            }
        }
    }

    pub fn shutdown_sensor_helper_if_any(&self) {
        let port = self.config.lock().unwrap().sensor_source.helper_http_port;
        let should_stop = {
            let mut t = self.sensor_tracker.lock().unwrap();
            let was = t.helper_enabled_this_session;
            t.helper_enabled_this_session = false;
            t.allow_both_this_session = false;
            was
        };
        if should_stop || crate::sensor_helper::is_helper_healthy(port) {
            stop_sensor_helper(port);
        }
    }

    pub fn disable_simulation(&self, app: &AppHandle) {
        let was_enabled = {
            let mut sim = self.simulation.lock().unwrap();
            let prev = sim.enabled;
            sim.enabled = false;
            prev
        };
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.simulation_enabled = false;
        }
        if was_enabled {
            if let Some(real_snap) = self.last_real_snapshot.lock().unwrap().clone() {
                let now_ms = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                self.apply_telemetry_snapshot(app, real_snap, now_ms);
            }
        }
    }

    fn compose_pet_frame(&self, tick_scene: bool) -> (RgbaImage, u8) {
        let (pet_cfg, all_overrides) = {
            let cfg = self.config.lock().unwrap();
            (cfg.pet.clone(), cfg.scene_overrides.clone())
        };
        if tick_scene {
            self.advance_scene_clock();
        }

        let profile = self.resolver.lock().unwrap().profile().clone();
        let snap_opt = self.snapshot.lock().unwrap().clone();

        let (scene_canvas, _scene_alert, _scene_hot, active_comp) = {
            let pack = self.pack.lock().unwrap();
            let pack_id = pack.manifest.id.clone();
            if let Some(ref loaded_scene) = pack.scene {
                let ov = all_overrides.get(&pack_id);
                let mut rt = self.scene_runtime.lock().unwrap();
                // Time is fed through `advance_scene_clock`; the render only reads it.
                let res = rt.render_scene(loaded_scene, ov, snap_opt.as_ref(), 0);
                if trace_enabled() {
                    eprintln!(
                        "[tray-trace] t={}ms pet={:?}",
                        trace_clock_ms(),
                        res.layer_frame_indices
                    );
                }
                (res.image, res.is_alert, res.is_hot, res.active_composites)
            } else {
                // A pack without scene layers has nothing to draw for the desktop sprite.
                let img = RgbaImage::new_transparent(32, 32);
                (img, false, false, Vec::new())
            }
        };

        *self.active_composites.lock().unwrap() = active_comp;

        let opts = PetRenderOptions {
            sprite_px: pet_cfg.size_px,
            dpi: self.dpi,
            show_metrics: pet_cfg.show_metrics,
            is_alert: false,
            is_hot: false,
            alert_label: None,
        };
        let chips = select_pet_metrics(snap_opt.as_ref(), &profile, None);
        let composed = render_pet_canvas(&scene_canvas, &opts, &chips);
        *self.last_pet_frame.lock().unwrap() = Some(composed.clone());
        (composed, pet_cfg.opacity)
    }

    pub fn render_and_dispatch_pet_frame(&self) {
        let pet_enabled = self.config.lock().unwrap().pet.enabled;
        if !pet_enabled {
            *self.last_pet_frame.lock().unwrap() = None;
            return;
        }
        let (composed, opacity) = self.compose_pet_frame(true);
        self.send_pet_command(PetWindowCommand::UpdateFrame {
            rgba: composed,
            opacity,
        });
    }

    pub fn get_pet_preview_frame(&self) -> (RgbaImage, u8) {
        let pet_cfg = self.config.lock().unwrap().pet.clone();
        let paused = *self.paused.lock().unwrap();
        if pet_cfg.enabled || paused {
            if let Some(cached) = self.last_pet_frame.lock().unwrap().clone() {
                return (cached, pet_cfg.opacity);
            }
        }
        self.compose_pet_frame(true)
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

    /// Recomputes which bound metrics are unreadable, updating badge / menu / notification
    /// only when the set changes.
    fn refresh_availability(&self, app: &AppHandle, snap: &TelemetrySnapshot) {
        let profile = self.resolver.lock().unwrap().profile().clone();
        let pet_enabled = self.config.lock().unwrap().pet.enabled;
        let overrides = {
            let pack_id = self.pack.lock().unwrap().manifest.id.clone();
            self.config.lock().unwrap().scene_overrides.get(&pack_id).cloned()
        };
        let bound = {
            let pack = self.pack.lock().unwrap();
            let tray_metrics: Vec<String> = pack
                .tray
                .as_ref()
                .map(|t| {
                    t.layers
                        .iter()
                        .filter_map(|l| {
                            let ov = overrides.as_ref().and_then(|o| o.layer_overrides.get(&l.id));
                            if !ov.and_then(|o| o.enabled).unwrap_or(l.enabled) {
                                return None;
                            }
                            ov.and_then(|o| o.metric.as_ref().map(|m| m.clone()))
                                .unwrap_or_else(|| l.metric.clone())
                        })
                        .collect()
                })
                .unwrap_or_default();
            let scene = if pet_enabled {
                pack.scene.as_ref().map(|s| (&s.def, overrides.as_ref()))
            } else {
                None
            };
            collect_bound_metrics_for_tray(&profile, scene, Some(&tray_metrics))
        };
        let next = unavailable_bound_metrics(Some(snap), &bound);

        let changed = {
            let mut cur = self.unavailable.lock().unwrap();
            if *cur != next {
                *cur = next.clone();
                true
            } else {
                false
            }
        };
        if !changed {
            return;
        }

        let lang = self.current_language();
        let total: usize = next.iter().map(|u| u.effects).sum();
        let menu_text = if next.is_empty() {
            None
        } else {
            Some(i18n::menu_unavailable_text(lang, next.len()))
        };
        self.send_ui_update(TrayUiUpdate::SetUnavailableMenu(menu_text));
        // Redraw the tray icon so the badge appears / disappears immediately.
        let icon = self.current_tray_icon();
        self.dispatch_tray_icon(icon);

        let keys: BTreeSet<String> = next.iter().map(|u| u.metric.clone()).collect();
        let fresh: Vec<String> = {
            let mut notified = self.notified_unavailable.lock().unwrap();
            if keys.is_empty() {
                notified.clear();
                Vec::new()
            } else {
                let fresh: Vec<String> =
                    keys.iter().filter(|k| !notified.contains(*k)).cloned().collect();
                notified.extend(keys.iter().cloned());
                notified.retain(|k| keys.contains(k));
                fresh
            }
        };
        if !fresh.is_empty() && !self.is_bench_mode() {
            let all: Vec<String> = keys.into_iter().collect();
            let body = i18n::notify_body(lang, &all, total);
            let title = i18n::strings(lang).notify_title;
            if let Err(err) = app.notification().builder().title(title).body(body).show() {
                eprintln!("[PulseSprite] Notification failed: {err}");
            }
        }
    }

    pub fn set_unavailable_policy(&self, app: &AppHandle, policy: UnavailablePolicy) {
        self.config.lock().unwrap().unavailable_policy = policy;
        self.resolver.lock().unwrap().set_policy(policy);
        self.scene_runtime.lock().unwrap().set_policy(policy);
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

    pub fn apply_telemetry_snapshot(
        &self,
        app: &AppHandle,
        mut snap: TelemetrySnapshot,
        now_ms: u64,
    ) {
        {
            let scales = self.config.lock().unwrap().metric_scales.clone();
            scales.apply_to_snapshot(&mut snap);
        }

        if !self.bench.fixed_visual {
            let resolved = self.resolver.lock().unwrap().process_telemetry(&snap, now_ms);
            let switched = resolved.visual_switched;
            *self.active_visual.lock().unwrap() = resolved;
            if switched {
                let icon = self.current_tray_icon();
                self.dispatch_tray_icon(icon);
            }
        }

        if !self.bench.fixed_visual {
            self.refresh_availability(app, &snap);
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

    pub fn update_metric_scales(
        &self,
        app: &AppHandle,
        scales: MetricScalesConfig,
    ) -> MetricScalesConfig {
        let normalized = scales.normalized();
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.metric_scales = normalized.clone();
        }
        self.save_config_if_normal();

        let sim_snap = {
            let sim = self.simulation.lock().unwrap();
            if sim.enabled {
                Some(sim.build_snapshot())
            } else {
                None
            }
        };
        let active_snap = sim_snap.or_else(|| self.last_real_snapshot.lock().unwrap().clone());
        if let Some(snap) = active_snap {
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            self.apply_telemetry_snapshot(app, snap, now_ms);
        }
        normalized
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
            (
                vis.target_fps,
                vis.state.clone(),
                format!("{:?}@{}/8", vis.fill_style, vis.fill_level),
            )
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
            unavailable_bound: self
                .unavailable
                .lock()
                .unwrap()
                .iter()
                .map(|u| format!("{} ({} effects) {}", u.metric, u.effects, u.reason))
                .collect(),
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
            has_tray_layers: loaded.tray.is_some(),
        };

        *self.pack.lock().unwrap() = loaded;
        self.scene_tray_picks.lock().unwrap().clear();
        self.image_cache.lock().unwrap().clear();
        *self.frame_index.lock().unwrap() = 0;
        self.tray_clock.lock().unwrap().0.reset();
        self.scene_runtime.lock().unwrap().reset();

        {
            let mut cfg = self.config.lock().unwrap();
            cfg.active_pack_id = Some(summary.id.clone());
            cfg.active_pack_path = Some(summary.path.to_string_lossy().to_string());
        }
        self.save_config_if_normal();

        let icon = self.current_tray_icon();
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
            let mut unavailable_in_menu = false;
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
                    TrayUiUpdate::SetUnavailableMenu(text) => {
                        let items = shared.menu_items.lock().unwrap().clone();
                        if let Some(m) = items {
                            match text {
                                Some(t) => {
                                    let _ = m.unavailable.set_text(t);
                                    if !unavailable_in_menu {
                                        let _ = m.menu.insert(&m.unavailable, 0);
                                        unavailable_in_menu = true;
                                    }
                                }
                                None => {
                                    if unavailable_in_menu {
                                        let _ = m.menu.remove(&m.unavailable);
                                        unavailable_in_menu = false;
                                    }
                                }
                            }
                        }
                    }
                    TrayUiUpdate::SetPauseText(label) => {
                        let item = shared.menu_items.lock().unwrap().as_ref().map(|m| m.pause.clone());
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
                            let _ = m.pause.set_text(labels.pause);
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
    .inner_size(920.0, 640.0)
    .min_inner_size(760.0, 540.0)
    .resizable(true)
    .build();

    if let Err(err) = build_res {
        eprintln!("[PulseSprite] Failed to build settings window: {err}");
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
        pet_cfg.enabled,
        pet_cfg.click_through,
    );
    let init_tooltip = i18n::strings(lang).tray_init_tooltip;

    let item_settings = MenuItem::with_id(app, "settings", labels.settings, true, None::<&str>)?;
    let item_pet_toggle =
        MenuItem::with_id(app, "toggle_pet_visible", labels.pet_toggle, true, None::<&str>)?;
    let item_pet_lock =
        MenuItem::with_id(app, "toggle_pet_lock", labels.pet_lock, true, None::<&str>)?;
    let item_pause = MenuItem::with_id(app, "toggle_pause", labels.pause, true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let item_unavailable = MenuItem::with_id(app, "open_settings_unavailable", "", true, None::<&str>)?;
    let item_quit = MenuItem::with_id(app, "quit", labels.quit, true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &item_settings,
            &item_pet_toggle,
            &item_pet_lock,
            &item_pause,
            &sep,
            &item_quit,
        ],
    )?;

    *shared.menu_items.lock().unwrap() = Some(TrayMenuItems {
        menu: menu.clone(),
        unavailable: item_unavailable.clone(),
        settings: item_settings.clone(),
        pet_toggle: item_pet_toggle.clone(),
        pet_lock: item_pet_lock.clone(),
        pause: item_pause.clone(),
        quit: item_quit.clone(),
    });

    let initial_icon = shared.current_tray_icon();

    let shared_menu = Arc::clone(&shared);
    let shared_click = Arc::clone(&shared);

    TrayIconBuilder::with_id(MAIN_TRAY_ID)
        .icon(initial_icon)
        .tooltip(init_tooltip)
        .menu(&menu)
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event(move |app, event| {
            let id = event.id().as_ref();
            if id == "settings" || id == "open_settings_unavailable" {
                open_settings_window(app, &shared_menu);
            } else if id == "toggle_pet_visible" {
                let mut cur = shared_menu.config.lock().unwrap().pet.clone();
                cur.enabled = !cur.enabled;
                shared_menu.apply_pet_config(cur);
            } else if id == "toggle_pet_lock" {
                let mut cur = shared_menu.config.lock().unwrap().pet.clone();
                cur.click_through = !cur.click_through;
                shared_menu.apply_pet_config(cur);
            } else if id == "toggle_pause" {
                shared_menu.toggle_pause(app);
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
