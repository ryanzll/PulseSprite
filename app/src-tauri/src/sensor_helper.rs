use crate::config::{SensorSourceConfig, SensorSourcePreference};
use pulsesprite_telemetry::{SensorBridgeConfig, TelemetrySnapshot};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SensorPromptKind {
    StartupNoServer,
    StartupConflictBoth,
    ExternalDisconnected,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorRuntimeStatus {
    pub config: SensorSourceConfig,
    pub active_source: String,
    pub active_source_label: String,
    pub external_server_online: bool,
    pub external_server_name: Option<String>,
    pub helper_exe_found: bool,
    pub helper_exe_path: Option<String>,
    pub helper_running: bool,
    pub pawnio_installed: bool,
    pub pending_prompt: Option<SensorPromptKind>,
    pub allow_both_this_session: bool,
}

#[derive(Debug, Default)]
pub struct SensorRuntimeTracker {
    pub startup_checked: bool,
    pub session_had_external: bool,
    pub external_miss_streak: u32,
    pub disconnected_dismissed_this_session: bool,
    pub allow_both_this_session: bool,
    pub helper_enabled_this_session: bool,
    pub pending_prompt: Option<SensorPromptKind>,
    pub last_external_online: bool,
    pub last_external_name: Option<String>,
    pub last_active_source: String,
    pub last_active_source_label: String,
}

impl SensorRuntimeTracker {
    pub fn build_bridge_config(&self, cfg: &SensorSourceConfig) -> SensorBridgeConfig {
        match cfg.preference {
            SensorSourcePreference::Disabled if !self.helper_enabled_this_session => {
                SensorBridgeConfig {
                    read_external: false,
                    external_http_port: cfg.external_http_port,
                    read_helper: false,
                    helper_http_port: cfg.helper_http_port,
                    prefer_helper_over_external: false,
                }
            }
            SensorSourcePreference::BuiltinPawnIo => SensorBridgeConfig {
                read_external: true,
                external_http_port: cfg.external_http_port,
                read_helper: self.helper_enabled_this_session,
                helper_http_port: cfg.helper_http_port,
                prefer_helper_over_external: self.helper_enabled_this_session,
            },
            _ => SensorBridgeConfig {
                read_external: true,
                external_http_port: cfg.external_http_port,
                read_helper: self.helper_enabled_this_session,
                helper_http_port: cfg.helper_http_port,
                prefer_helper_over_external: self.allow_both_this_session
                    && self.helper_enabled_this_session,
            },
        }
    }

    pub fn update_from_snapshot(&mut self, snap: &TelemetrySnapshot) {
        let mut chosen_src: Option<String> = None;
        for key in ["fan.cpu", "fan.sys", "temp.cpu"] {
            if let Some(m) = snap.metrics.get(key) {
                if m.available {
                    let s = m.source.as_str();
                    if s.contains("PulseSpriteSensorHelper")
                        || s.contains("HWiNFO")
                        || s.contains("LibreHardwareMonitor")
                        || s.contains("OpenHardwareMonitor")
                    {
                        chosen_src = Some(s.to_string());
                        break;
                    }
                }
            }
        }

        if let Some(src) = chosen_src {
            if src.contains("PulseSpriteSensorHelper") {
                self.last_active_source = "builtin_helper".to_string();
                self.last_active_source_label = src;
            } else {
                self.last_active_source = "external".to_string();
                self.last_active_source_label = src.clone();
                self.last_external_online = true;
                self.last_external_name = Some(src);
                self.session_had_external = true;
                self.external_miss_streak = 0;
                self.disconnected_dismissed_this_session = false;
                if self.pending_prompt == Some(SensorPromptKind::ExternalDisconnected) {
                    self.pending_prompt = None;
                }
            }
        } else {
            self.last_active_source = "none".to_string();
            self.last_active_source_label.clear();
        }
    }

    pub fn to_status(&self, cfg: &SensorSourceConfig) -> SensorRuntimeStatus {
        let helper_path = find_helper_exe();
        let helper_running = is_helper_healthy(cfg.helper_http_port);
        SensorRuntimeStatus {
            config: cfg.clone(),
            active_source: if self.last_active_source.is_empty() {
                "none".to_string()
            } else {
                self.last_active_source.clone()
            },
            active_source_label: self.last_active_source_label.clone(),
            external_server_online: self.last_external_online,
            external_server_name: self.last_external_name.clone(),
            helper_exe_found: helper_path.is_some(),
            helper_exe_path: helper_path.map(|p| p.to_string_lossy().to_string()),
            helper_running,
            pawnio_installed: is_pawnio_installed(),
            pending_prompt: self.pending_prompt,
            allow_both_this_session: self.allow_both_this_session,
        }
    }
}

pub fn is_external_snapshot_active(snap: &TelemetrySnapshot) -> bool {
    for key in ["fan.cpu", "fan.sys", "temp.cpu", "temp.gpu"] {
        if let Some(m) = snap.metrics.get(key) {
            if m.available {
                let s = m.source.as_str();
                if s.contains("HWiNFO")
                    || s.contains("LibreHardwareMonitor")
                    || s.contains("OpenHardwareMonitor")
                {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream};
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use std::thread;
    use std::time::Duration;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
    };
    use windows::Win32::System::Threading::{WaitForSingleObject, CREATE_NO_WINDOW, INFINITE};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

    const HELPER_EXE_NAME: &str = "PulseSpriteSensorHelper.exe";
    const PAWNIO_SETUP_URL: &str =
        "https://github.com/namazso/PawnIO.Setup/releases/latest/download/PawnIO_setup.exe";
    const PAWNIO_RELEASES_URL: &str = "https://github.com/namazso/PawnIO.Setup/releases";

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn reg_hklm_key_exists(subkey: &str) -> bool {
        let wide = to_wide(subkey);
        let mut hkey = HKEY::default();
        let rc = unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                PCWSTR::from_raw(wide.as_ptr()),
                0,
                KEY_READ,
                &mut hkey,
            )
        };
        if rc == ERROR_SUCCESS {
            unsafe {
                let _ = RegCloseKey(hkey);
            }
            true
        } else {
            false
        }
    }

    pub fn is_pawnio_installed() -> bool {
        reg_hklm_key_exists(r"SYSTEM\CurrentControlSet\Services\PawnIO")
            || reg_hklm_key_exists(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO")
            || std::path::Path::new(r"C:\Program Files\PawnIO\uninstall.exe").exists()
    }

    pub fn find_helper_exe() -> Option<PathBuf> {
        if let Ok(cur_exe) = std::env::current_exe() {
            if let Some(dir) = cur_exe.parent() {
                let colocated = dir.join(HELPER_EXE_NAME);
                if colocated.is_file() {
                    return Some(colocated);
                }
                let mut ancestor = Some(dir);
                for _ in 0..4 {
                    if let Some(a) = ancestor {
                        let candidate = a
                            .join("tools")
                            .join("sensor-helper")
                            .join("bin")
                            .join("Release")
                            .join("net10.0-windows")
                            .join("win-x64")
                            .join("publish")
                            .join(HELPER_EXE_NAME);
                        if candidate.is_file() {
                            return Some(candidate);
                        }
                        ancestor = a.parent();
                    }
                }
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            let candidates = [
                cwd.join(HELPER_EXE_NAME),
                cwd.join("tools")
                    .join("sensor-helper")
                    .join("bin")
                    .join("Release")
                    .join("net10.0-windows")
                    .join("win-x64")
                    .join("publish")
                    .join(HELPER_EXE_NAME),
                cwd.join("target").join("release").join(HELPER_EXE_NAME),
            ];
            for c in candidates {
                if c.is_file() {
                    return Some(c);
                }
            }
        }
        None
    }

    fn pawnio_cache_path() -> PathBuf {
        dirs::data_local_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("PulseSprite")
            .join("PawnIO_setup.exe")
    }

    fn find_pawnio_setup_exe() -> Option<PathBuf> {
        if let Ok(cur_exe) = std::env::current_exe() {
            if let Some(dir) = cur_exe.parent() {
                let colocated = dir.join("PawnIO_setup.exe");
                if colocated.is_file() {
                    return Some(colocated);
                }
            }
        }
        let cached = pawnio_cache_path();
        if cached.is_file() {
            return Some(cached);
        }
        None
    }

    fn shell_execute_runas(
        exe_path: &std::path::Path,
        args: &str,
        show: i32,
        wait_exit: bool,
    ) -> Result<(), String> {
        let verb_w = to_wide("runas");
        let file_w = to_wide(&exe_path.to_string_lossy());
        let params_w = to_wide(args);
        let dir_w = exe_path
            .parent()
            .map(|p| to_wide(&p.to_string_lossy()))
            .unwrap_or_else(|| to_wide(""));

        let mut sei = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS,
            lpVerb: PCWSTR::from_raw(verb_w.as_ptr()),
            lpFile: PCWSTR::from_raw(file_w.as_ptr()),
            lpParameters: if args.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR::from_raw(params_w.as_ptr())
            },
            lpDirectory: if dir_w.len() > 1 {
                PCWSTR::from_raw(dir_w.as_ptr())
            } else {
                PCWSTR::null()
            },
            nShow: show,
            ..Default::default()
        };

        if let Err(err) = unsafe { ShellExecuteExW(&mut sei) } {
            if err.code() == ERROR_CANCELLED.to_hresult() {
                return Err("UAC cancelled by user".to_string());
            }
            return Err(format!("ShellExecuteExW failed: {err}"));
        }

        if wait_exit && !sei.hProcess.is_invalid() {
            unsafe {
                let _ = WaitForSingleObject(sei.hProcess, INFINITE);
                let _ = CloseHandle(sei.hProcess);
            }
        } else if !sei.hProcess.is_invalid() {
            unsafe {
                let _ = CloseHandle(sei.hProcess);
            }
        }
        Ok(())
    }

    fn helper_http_request(port: u16, path: &str, timeout_ms: u64) -> Result<String, String> {
        let addr: SocketAddr = format!("127.0.0.1:{port}")
            .parse()
            .map_err(|e| format!("invalid helper addr: {e}"))?;
        let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms))
            .map_err(|e| format!("connect failed: {e}"))?;
        let _ = stream.set_read_timeout(Some(Duration::from_millis(timeout_ms)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(timeout_ms)));
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
        );
        stream
            .write_all(req.as_bytes())
            .map_err(|e| format!("write failed: {e}"))?;
        let mut buf = String::new();
        let _ = stream.read_to_string(&mut buf);
        Ok(buf)
    }

    pub fn is_helper_healthy(port: u16) -> bool {
        helper_http_request(port, "/health", 200)
            .is_ok_and(|resp| resp.contains("200 OK") && resp.contains("\"ok\":true"))
    }

    pub fn start_sensor_helper(port: u16) -> Result<(), String> {
        if is_helper_healthy(port) {
            return Ok(());
        }
        let exe = find_helper_exe().ok_or_else(|| {
            format!(
                "{HELPER_EXE_NAME} not found in PulseSprite.exe directory"
            )
        })?;
        let args = format!("--port {port} --parent-pid {}", std::process::id());
        shell_execute_runas(&exe, &args, SW_HIDE.0, false)?;

        for _ in 0..30 {
            if is_helper_healthy(port) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(200));
        }
        Err("PulseSpriteSensorHelper started but did not respond on loopback port in time".to_string())
    }

    pub fn stop_sensor_helper(port: u16) {
        let _ = helper_http_request(port, "/shutdown", 350);
    }

    pub fn install_pawnio() -> Result<bool, String> {
        if is_pawnio_installed() {
            return Ok(true);
        }
        let setup_path = match find_pawnio_setup_exe() {
            Some(p) => p,
            None => {
                let dst = pawnio_cache_path();
                if let Some(parent) = dst.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let ps_cmd = format!(
                    "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -UseBasicParsing -Uri '{}' -OutFile '{}'",
                    PAWNIO_SETUP_URL,
                    dst.to_string_lossy().replace('\'', "''")
                );
                let out = Command::new("powershell.exe")
                    .args(["-NoProfile", "-NonInteractive", "-Command", &ps_cmd])
                    .creation_flags(CREATE_NO_WINDOW.0)
                    .output()
                    .map_err(|e| format!("failed to launch PowerShell downloader: {e}"))?;
                if !out.status.success() || !dst.is_file() {
                    let _ = open_url_in_browser(PAWNIO_RELEASES_URL);
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    return Err(format!(
                        "Failed to download PawnIO_setup.exe automatically (opened GitHub releases page). Details: {}",
                        stderr.trim()
                    ));
                }
                dst
            }
        };

        shell_execute_runas(&setup_path, "-install -silent", SW_HIDE.0, true)?;
        Ok(is_pawnio_installed())
    }

    fn auto_detect_external_app_path() -> Option<PathBuf> {
        let mut dirs_to_check: Vec<PathBuf> = vec![
            PathBuf::from(r"C:\Program Files\LibreHardwareMonitor"),
            PathBuf::from(r"C:\Program Files (x86)\LibreHardwareMonitor"),
            PathBuf::from(r"C:\Program Files\HWiNFO64"),
        ];
        if let Some(dl) = dirs::download_dir() {
            dirs_to_check.push(dl.join("LibreHardwareMonitor"));
            dirs_to_check.push(dl);
        }
        if let Some(dt) = dirs::desktop_dir() {
            dirs_to_check.push(dt.join("LibreHardwareMonitor"));
            dirs_to_check.push(dt);
        }
        if let Some(la) = dirs::data_local_dir() {
            dirs_to_check.push(la.join("Programs").join("LibreHardwareMonitor"));
        }

        for dir in dirs_to_check {
            for name in ["LibreHardwareMonitor.exe", "HWiNFO64.exe"] {
                let p = dir.join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
        None
    }

    pub fn launch_external_server(configured_path: Option<&str>) -> Result<String, String> {
        let target = configured_path
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_file())
            .or_else(auto_detect_external_app_path)
            .ok_or_else(|| "EXTERNAL_APP_NOT_FOUND".to_string())?;

        shell_execute_runas(&target, "", SW_SHOWNORMAL.0, false)?;
        Ok(target.to_string_lossy().to_string())
    }

    pub fn pick_executable_file_dialog() -> Option<String> {
        let script = r#"
Add-Type -AssemblyName System.Windows.Forms
$dlg = New-Object System.Windows.Forms.OpenFileDialog
$dlg.Filter = "Hardware Monitor (*.exe)|*.exe"
$dlg.Title = "Select LibreHardwareMonitor.exe or HWiNFO64.exe"
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
    [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
    Write-Output $dlg.FileName
}
"#;
        let out = Command::new("powershell.exe")
            .args(["-NoProfile", "-STA", "-Command", script])
            .creation_flags(CREATE_NO_WINDOW.0)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if chosen.is_empty() {
            None
        } else {
            Some(chosen)
        }
    }

    fn open_url_in_browser(url: &str) -> Result<(), String> {
        Command::new("cmd")
            .args(["/C", "start", "", url])
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("failed to open url: {e}"))
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn is_pawnio_installed() -> bool {
        false
    }
    pub fn find_helper_exe() -> Option<PathBuf> {
        None
    }
    pub fn is_helper_healthy(_port: u16) -> bool {
        false
    }
    pub fn start_sensor_helper(_port: u16) -> Result<(), String> {
        Err("PulseSpriteSensorHelper is only supported on Windows".to_string())
    }
    pub fn stop_sensor_helper(_port: u16) {}
    pub fn install_pawnio() -> Result<bool, String> {
        Err("PawnIO is only supported on Windows".to_string())
    }
    pub fn launch_external_server(_configured_path: Option<&str>) -> Result<String, String> {
        Err("External sensor launch is only supported on Windows".to_string())
    }
    pub fn pick_executable_file_dialog() -> Option<String> {
        None
    }
}

pub use imp::{
    find_helper_exe, install_pawnio, is_helper_healthy, is_pawnio_installed,
    launch_external_server, pick_executable_file_dialog, start_sensor_helper, stop_sensor_helper,
};
