//! Startup guard for the Windows "lite" build (`require-dotnet-runtime` feature).
//!
//! The lite package ships a framework-dependent `PulseSpriteSensorHelper.exe`, so the
//! app requires an installed .NET 10 runtime. The bundled-runtime build does not compile
//! this module at all: its helper carries the runtime inside the executable.
//!
//! The check runs exactly once, before the Tauri app (tray and floating sprite) starts.
//! If the runtime is missing, a top-most dialog offers the download page and the process
//! exits without starting any UI.

use crate::cli::BenchConfig;
use crate::config::load_app_config;
use crate::i18n;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use windows::core::{w, PCWSTR};
#[cfg(windows)]
use windows::Win32::UI::Shell::ShellExecuteW;
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, MB_ICONWARNING, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, IDYES, SW_SHOWNORMAL,
};

const REQUIRED_MAJOR: u32 = 10;
const DOWNLOAD_URL: &str = "https://dotnet.microsoft.com/download/dotnet/10.0";

/// Called once from `run()`. Returns normally when the runtime is available; otherwise
/// shows the download prompt (unless running in a bench/test mode) and exits.
pub fn enforce_runtime_or_exit(bench: &BenchConfig) {
    let available = !bench.simulate_missing_dotnet && runtime_available(REQUIRED_MAJOR);
    if available {
        return;
    }

    // Bench runs are automated. Never block them on a modal dialog: a missing runtime is
    // a hard failure (exit 2) that the verification script can detect.
    if bench.runtime_check_exit || bench.fixed_visual || bench.info_out.is_some() {
        eprintln!(
            "[PulseSprite] .NET {REQUIRED_MAJOR} runtime is required but was not found; exiting."
        );
        std::process::exit(2);
    }

    let lang = load_app_config().language;
    if show_download_prompt(i18n::strings(lang).runtime_missing_message) {
        open_download_page();
    }
    std::process::exit(2);
}

fn runtime_available(major: u32) -> bool {
    installed_runtime_version(major).is_some()
}

/// Finds any installed `Microsoft.NETCore.App` with the requested major version.
/// Returns the version string (e.g. "10.0.13") when found.
fn installed_runtime_version(major: u32) -> Option<String> {
    for root in dotnet_install_roots() {
        if let Some(version) = scan_shared_framework(&root, major) {
            return Some(version);
        }
    }
    query_dotnet_cli(major)
}

fn dotnet_install_roots() -> Vec<PathBuf> {
    fn push_unique(roots: &mut Vec<PathBuf>, path: PathBuf) {
        if path.is_dir() && !roots.iter().any(|existing| existing == &path) {
            roots.push(path);
        }
    }

    let mut roots = Vec::new();
    if let Some(root) = std::env::var_os("DOTNET_ROOT") {
        let root = PathBuf::from(root);
        if !root.as_os_str().is_empty() {
            push_unique(&mut roots, root);
        }
    }
    for key in ["ProgramFiles", "ProgramW6432"] {
        if let Some(dir) = std::env::var_os(key) {
            push_unique(&mut roots, PathBuf::from(dir).join("dotnet"));
        }
    }
    roots
}

fn scan_shared_framework(root: &Path, major: u32) -> Option<String> {
    let shared = root.join("shared").join("Microsoft.NETCore.App");
    let entries = std::fs::read_dir(shared).ok()?;
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        if major_of(&name) == Some(major) {
            found.push(name);
        }
    }
    found.sort_by_key(|v| version_key(v));
    found.pop()
}

/// Fallback for non-default install locations: ask the .NET host itself.
fn query_dotnet_cli(major: u32) -> Option<String> {
    let mut command = Command::new("dotnet");
    command.arg("--list-runtimes");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_list_runtimes(&text, major)
}

fn major_of(version: &str) -> Option<u32> {
    version.split('.').next()?.parse().ok()
}

fn version_key(version: &str) -> (u32, u32, u32) {
    let mut parts = version.split('.');
    let major = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    (major, minor, patch)
}

fn parse_list_runtimes(text: &str, major: u32) -> Option<String> {
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        if parts.next() != Some("Microsoft.NETCore.App") {
            continue;
        }
        let Some(version) = parts.next() else {
            continue;
        };
        if major_of(version) == Some(major) {
            return Some(version.to_string());
        }
    }
    None
}

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Shows the top-most Yes/No dialog. Returns true when the user chose Yes.
#[cfg(windows)]
fn show_download_prompt(message: &str) -> bool {
    let text = to_wide(message);
    let result = unsafe {
        MessageBoxW(
            None,
            PCWSTR::from_raw(text.as_ptr()),
            w!("PulseSprite"),
            MB_YESNO | MB_ICONWARNING | MB_TOPMOST | MB_SETFOREGROUND,
        )
    };
    result == IDYES
}

#[cfg(windows)]
fn open_download_page() {
    let url = to_wide(DOWNLOAD_URL);
    unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            PCWSTR::from_raw(url.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn dotnet_list_runtimes_parsing_matches_major_only() {
        let text = "\
Microsoft.AspNetCore.App 10.0.13 [C:\\Program Files\\dotnet\\shared\\Microsoft.AspNetCore.App]
Microsoft.NETCore.App 8.0.34 [C:\\Program Files\\dotnet\\shared\\Microsoft.NETCore.App]
Microsoft.NETCore.App 10.0.13 [C:\\Program Files\\dotnet\\shared\\Microsoft.NETCore.App]
Microsoft.WindowsDesktop.App 10.0.13 [C:\\Program Files\\dotnet\\shared\\Microsoft.WindowsDesktop.App]
";
        assert_eq!(parse_list_runtimes(text, 10), Some("10.0.13".to_string()));
        assert_eq!(parse_list_runtimes(text, 8), Some("8.0.34".to_string()));
        assert_eq!(parse_list_runtimes(text, 9), None);
    }

    #[test]
    fn shared_framework_scan_selects_the_highest_patch_of_the_major() {
        let root = std::env::temp_dir().join(format!(
            "pulsesprite_runtime_scan_{}",
            std::process::id()
        ));
        let shared = root
            .join("shared")
            .join("Microsoft.NETCore.App");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(shared.join("10.0.9")).unwrap();
        fs::create_dir_all(shared.join("10.0.13")).unwrap();
        fs::create_dir_all(shared.join("8.0.34")).unwrap();

        assert_eq!(scan_shared_framework(&root, 10), Some("10.0.13".to_string()));
        assert_eq!(scan_shared_framework(&root, 8), Some("8.0.34".to_string()));
        assert_eq!(scan_shared_framework(&root, 9), None);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn version_major_parsing_rejects_non_versions() {
        assert_eq!(major_of("10.0.13"), Some(10));
        assert_eq!(major_of("8"), Some(8));
        assert_eq!(major_of("preview"), None);
        assert_eq!(version_key("10.0.13"), (10, 0, 13));
    }
}
