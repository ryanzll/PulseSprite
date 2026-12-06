mod cli;
mod commands;
mod config;
mod i18n;
mod pet_window;
mod platform;
#[cfg(all(windows, feature = "require-dotnet-runtime"))]
mod runtime_check;
mod sensor_helper;
mod state;
mod tray;

use cli::parse_cli_config;
use config::{load_app_config, SensorSourcePreference};
use pet_window::{PetWindowCommand, PetWindowEvent, PetWindowHandle, PetWindowInit};
use pulsesprite_telemetry::{probe_external_sensor_server, TelemetryCollector};
use sensor_helper::SensorPromptKind;
use state::{AppSharedState, SimulationState};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{Manager, RunEvent, WindowEvent};
use tauri::AppHandle;
use tray::{build_tray, open_settings_window, start_tray_ui_worker, SETTINGS_WINDOW_LABEL};

/// Minimum time between two tray icon updates (the 10 fps anti-flicker ceiling).
const TRAY_REFRESH_INTERVAL_MS: u64 = 100;

fn spawn_background_workers(app: AppHandle, shared: Arc<AppSharedState>) {
    // 1. Animation loop: the tray layers and the scene pet read frames from the shared scene clock;
    // the tray icon is refreshed at most once per TRAY_REFRESH_INTERVAL_MS (10 fps ceiling).
    let shared_anim = Arc::clone(&shared);
    thread::spawn(move || loop {
        if *shared_anim.paused.lock().unwrap() {
            // Forget the last tick so the pause is not counted as animation time.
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
                shared_tel.apply_telemetry_snapshot(&app_tel, snap);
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
                    sh.apply_telemetry_snapshot(&app_h, fallback_snap);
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
        match platform::SingleInstanceGuard::acquire() {
            Some(guard) => Some(guard),
            None => {
                eprintln!("[PulseSprite] Another instance is already running; exiting cleanly.");
                return;
            }
        }
    } else {
        None
    };

    // Windows lite build only: the bundled sensor helper is framework-dependent, so the
    // app requires an installed .NET 10 runtime. Check once at startup, before any UI
    // exists. The bundled-runtime build does not compile this module.
    #[cfg(all(windows, feature = "require-dotnet-runtime"))]
    runtime_check::enforce_runtime_or_exit(&bench);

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
            commands::get_full_state,
            commands::reset_default_bindings,
            commands::save_binding_profile,
            commands::select_pack,
            commands::reload_packs,
            commands::get_tray_preview_frame,
            commands::get_pet_preview_frame,
            commands::set_simulation,
            commands::open_packs_folder,
            commands::import_pack_zip,
            commands::apply_pack_default_bindings,
            commands::set_autostart,
            commands::toggle_pause,
            commands::update_pet_config,
            commands::reset_pet_position,
            commands::save_scene_override,
            commands::reset_scene_override,
            commands::set_language,
            commands::update_metric_scales,
            commands::reset_metric_scales,
            commands::resolve_sensor_prompt,
            commands::update_sensor_source_config,
            commands::install_pawnio_driver,
            commands::start_builtin_sensor_helper,
            commands::stop_builtin_sensor_helper,
            commands::launch_external_sensor_app,
            commands::browse_external_sensor_app,
            commands::reprobe_sensor_sources,
            commands::set_unavailable_policy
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
