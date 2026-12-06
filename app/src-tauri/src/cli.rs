use std::env;
use std::path::PathBuf;

/// Command-line flags (benchmark / test hooks and `--dev`).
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
    /// Test hook: force the lite build's .NET runtime check to report "missing".
    pub simulate_missing_dotnet: bool,
    /// Test hook: with a missing runtime, exit silently instead of opening the prompt dialog.
    pub runtime_check_exit: bool,
}

pub fn parse_cli_config() -> BenchConfig {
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
        simulate_missing_dotnet: false,
        runtime_check_exit: false,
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
        } else if arg == "--simulate-missing-dotnet" {
            cfg.simulate_missing_dotnet = true;
        } else if arg == "--runtime-check-exit" {
            cfg.runtime_check_exit = true;
        }
    }

    cfg
}
