use crate::config::{save_app_config, AppConfig};
use crate::i18n::{self, AppLanguage};
use crate::pet_window::PetWindowHandle;
use crate::platform;
use crate::sensor_helper::SensorRuntimeTracker;
use pulsesprite_core::{
    build_fallback_pack,
    load_pack_from_path, scan_available_packs, BindingResolver, FillStyle,
    LoadedPackV2, MoodTintLevel, PackSummary, ResolvedVisual, RgbaImage, SceneRuntime, UnavailableMetric,
};
use pulsesprite_telemetry::TelemetrySnapshot;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use std::time::Instant;
use tauri::AppHandle;
use crate::cli::BenchConfig;
use crate::tray::{
    TrayMenuItems, TrayUiUpdate,
};

mod bench;
mod packs;
mod pet;
mod sensors;
mod simulation;
mod telemetry;
mod tray_icon;

pub use packs::{discover_pack_roots, user_packs_dir};
pub use simulation::{SimMetricInput, SimulationState};
use packs::fallback_rgba_image;

/// `PULSESPRITE_TRAY_TRACE=1` logs the tray and desktop-sprite frame index of the tray layer.
pub(crate) fn trace_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("PULSESPRITE_TRAY_TRACE").is_some())
}

pub(crate) fn trace_clock_ms() -> u128 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis()
}

pub struct AppSharedState {
    pub pack: Mutex<LoadedPackV2>,
    pub available_packs: Mutex<Vec<PackSummary>>,
    pub resolver: Mutex<BindingResolver>,
    pub config: Mutex<AppConfig>,
    pub simulation: Mutex<SimulationState>,
    pub bench: BenchConfig,
    pub paused: Mutex<bool>,
    pub active_visual: Mutex<ResolvedVisual>,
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
    pub dpi: u32,
}

impl AppSharedState {
    pub fn init(bench: BenchConfig, mut config: AppConfig) -> Self {
        let dpi = platform::system_dpi();
        let tray_px = platform::tray_icon_size();
        let fb = fallback_rgba_image();
        let roots = discover_pack_roots();
        let available_packs = scan_available_packs(&roots);

        let loaded_pack = if let Some(explicit_dir) = &bench.pack_dir {
            load_pack_from_path(explicit_dir, tray_px, fb.clone())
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
            load_pack_from_path(&saved_path, tray_px, fb.clone())
                .unwrap_or_else(|_| {
                    Self::load_first_available(&available_packs, tray_px, fb.clone())
                })
        } else {
            Self::load_first_available(&available_packs, tray_px, fb)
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
                mood_tint: MoodTintLevel::Normal,
                fill_style: FillStyle::Backdrop,
                fill_level: if bench.prop == "none" || bench.prop == "builtin:none" {
                    0
                } else {
                    4
                },
                fill_color: "#36d7cf".to_string(),
                status_desc: format!("Bench固定: {}", bench.state),
                visual_switched: true,
                tint_color: None,
                tint_strength: 0.0,
            }
        } else {
            ResolvedVisual {
                mood_tint: MoodTintLevel::Normal,
                tint_color: None,
                tint_strength: 0.0,
                fill_style: config.binding_profile.tray_bindings.fill_gauge.style,
                fill_level: 0,
                fill_color: config.binding_profile.tray_bindings.fill_gauge.color.clone(),
                status_desc: "初始化".to_string(),
                visual_switched: true,
            }
        };

        let sim = SimulationState {
            enabled: false,
            ..Default::default()
        };

        let resolver = BindingResolver::new(config.binding_profile.clone());
        let mut scene_runtime = SceneRuntime::default();
        scene_runtime.set_policy(config.unavailable_policy);

        Self {
            pack: Mutex::new(loaded_pack),
            available_packs: Mutex::new(available_packs),
            resolver: Mutex::new(resolver),
            config: Mutex::new(config),
            simulation: Mutex::new(sim),
            bench,
            paused: Mutex::new(paused),
            active_visual: Mutex::new(initial_visual),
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
            dpi,
        }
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

    pub fn current_language(&self) -> AppLanguage {
        self.config.lock().unwrap().language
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
}
