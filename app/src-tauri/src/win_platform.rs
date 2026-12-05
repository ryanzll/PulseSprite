#[cfg(windows)]
mod imp {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS,
        HANDLE,
    };
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
        RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE,
        REG_SZ, REG_VALUE_TYPE,
    };
    use windows::Win32::System::Threading::CreateMutexW;

    const SINGLE_INSTANCE_MUTEX_NAME: &str = "Local\\PulseSprite_SingleInstance_v2";
    const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const RUN_VALUE_NAME: &str = "PulseSprite";

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn format_autostart_command(exe_path: &std::path::Path) -> String {
        format!("\"{}\"", exe_path.display())
    }

    pub fn encode_reg_sz_bytes(value: &str) -> Vec<u8> {
        let wide = to_wide(value);
        let mut bytes = Vec::with_capacity(wide.len() * 2);
        for unit in wide {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        bytes
    }

    pub struct SingleInstanceGuard(HANDLE);

    unsafe impl Send for SingleInstanceGuard {}
    unsafe impl Sync for SingleInstanceGuard {}

    impl SingleInstanceGuard {
        pub fn acquire() -> Option<Self> {
            Self::acquire_named(SINGLE_INSTANCE_MUTEX_NAME)
        }

        pub fn acquire_named(name: &str) -> Option<Self> {
            let wide = to_wide(name);
            let handle = unsafe { CreateMutexW(None, false, PCWSTR::from_raw(wide.as_ptr())) }.ok()?;
            let err = unsafe { GetLastError() };
            if err == ERROR_ALREADY_EXISTS {
                unsafe {
                    let _ = CloseHandle(handle);
                }
                return None;
            }
            Some(Self(handle))
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    pub fn is_run_entry_present(subkey: &str, value_name: &str) -> bool {
        let sub_w = to_wide(subkey);
        let val_w = to_wide(value_name);
        let mut hkey = HKEY::default();
        let open_err = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR::from_raw(sub_w.as_ptr()),
                0,
                KEY_READ,
                &mut hkey,
            )
        };
        if open_err != ERROR_SUCCESS {
            return false;
        }
        let mut vtype = REG_VALUE_TYPE::default();
        let mut size: u32 = 0;
        let query_err = unsafe {
            RegQueryValueExW(
                hkey,
                PCWSTR::from_raw(val_w.as_ptr()),
                None,
                Some(&mut vtype),
                None,
                Some(&mut size),
            )
        };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        query_err == ERROR_SUCCESS && size > 0
    }

    pub fn set_run_entry(subkey: &str, value_name: &str, value: Option<&str>) -> Result<(), String> {
        let sub_w = to_wide(subkey);
        let val_w = to_wide(value_name);

        if let Some(cmd) = value {
            let mut hkey = HKEY::default();
            let create_err = unsafe {
                RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR::from_raw(sub_w.as_ptr()),
                    0,
                    None,
                    REG_OPTION_NON_VOLATILE,
                    KEY_WRITE,
                    None,
                    &mut hkey,
                    None,
                )
            };
            if create_err != ERROR_SUCCESS {
                return Err(format!("open/create Run key failed: {:?}", create_err));
            }
            let bytes = encode_reg_sz_bytes(cmd);
            let set_err = unsafe {
                RegSetValueExW(
                    hkey,
                    PCWSTR::from_raw(val_w.as_ptr()),
                    0,
                    REG_SZ,
                    Some(&bytes),
                )
            };
            unsafe {
                let _ = RegCloseKey(hkey);
            }
            if set_err != ERROR_SUCCESS {
                return Err(format!("set Run value failed: {:?}", set_err));
            }
        } else {
            let mut hkey = HKEY::default();
            let open_err = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR::from_raw(sub_w.as_ptr()),
                    0,
                    KEY_WRITE,
                    &mut hkey,
                )
            };
            if open_err == ERROR_FILE_NOT_FOUND {
                return Ok(());
            }
            if open_err != ERROR_SUCCESS {
                return Err(format!("open Run key for delete failed: {:?}", open_err));
            }
            let del_err = unsafe { RegDeleteValueW(hkey, PCWSTR::from_raw(val_w.as_ptr())) };
            unsafe {
                let _ = RegCloseKey(hkey);
            }
            if del_err != ERROR_SUCCESS && del_err != ERROR_FILE_NOT_FOUND {
                return Err(format!("delete Run value failed: {:?}", del_err));
            }
        }
        Ok(())
    }

    pub fn is_autostart_enabled() -> bool {
        is_run_entry_present(RUN_SUBKEY, RUN_VALUE_NAME)
    }

    pub fn set_autostart_enabled(enabled: bool) -> Result<bool, String> {
        if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| format!("resolve current_exe failed: {e}"))?;
            let quoted = format_autostart_command(&exe);
            set_run_entry(RUN_SUBKEY, RUN_VALUE_NAME, Some(&quoted))?;
        } else {
            set_run_entry(RUN_SUBKEY, RUN_VALUE_NAME, None)?;
        }
        Ok(is_autostart_enabled())
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::path::Path;

        #[test]
        fn single_instance_mutex_blocks_second_holder_until_dropped() {
            let name = format!("Local\\PulseSprite_UnitTest_{}", std::process::id());
            let first = SingleInstanceGuard::acquire_named(&name);
            assert!(first.is_some(), "first mutex holder must succeed");
            let second = SingleInstanceGuard::acquire_named(&name);
            assert!(second.is_none(), "second holder must be rejected while first is alive");
            drop(first);
            let third = SingleInstanceGuard::acquire_named(&name);
            assert!(third.is_some(), "holder after drop must succeed");
        }

        #[test]
        fn autostart_command_quotes_path_and_encodes_null_terminated_utf16() {
            let cmd = format_autostart_command(Path::new(r"C:\Program Files\PulseSprite\PulseSprite.exe"));
            assert_eq!(cmd, r#""C:\Program Files\PulseSprite\PulseSprite.exe""#);

            let bytes = encode_reg_sz_bytes("AB");
            assert_eq!(bytes, vec![b'A', 0, b'B', 0, 0, 0]);
        }

        #[test]
        fn nonexistent_registry_run_key_reports_false() {
            let missing_subkey = format!("Software\\PulseSprite_NonExistent_Test_{}", std::process::id());
            assert!(!is_run_entry_present(&missing_subkey, RUN_VALUE_NAME));
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::fs::{self, File, OpenOptions};
    use std::os::unix::io::AsRawFd;
    use std::path::{Path, PathBuf};

    const LAUNCH_AGENT_LABEL: &str = "com.pulsesprite.app";

    /// Holds an exclusive `flock` on a lock file for the lifetime of the process.
    pub struct SingleInstanceGuard(#[allow(dead_code)] File);

    impl SingleInstanceGuard {
        pub fn acquire() -> Option<Self> {
            let dir = dirs::data_local_dir()?.join("PulseSprite");
            fs::create_dir_all(&dir).ok()?;
            Self::acquire_at(&dir.join("instance.lock"))
        }

        pub fn acquire_at(path: &Path) -> Option<Self> {
            let file = OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(path)
                .ok()?;
            let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
            (rc == 0).then_some(Self(file))
        }
    }

    fn xml_escape(s: &str) -> String {
        s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    }

    pub fn render_launch_agent_plist(exe_path: &Path) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
    <key>Label</key>\n    <string>{label}</string>\n\
    <key>ProgramArguments</key>\n    <array>\n        <string>{exe}</string>\n    </array>\n\
    <key>RunAtLoad</key>\n    <true/>\n\
    <key>ProcessType</key>\n    <string>Interactive</string>\n\
</dict>\n\
</plist>\n",
            label = LAUNCH_AGENT_LABEL,
            exe = xml_escape(&exe_path.to_string_lossy()),
        )
    }

    fn launch_agent_path() -> Option<PathBuf> {
        dirs::home_dir().map(|h| {
            h.join("Library")
                .join("LaunchAgents")
                .join(format!("{LAUNCH_AGENT_LABEL}.plist"))
        })
    }

    pub fn is_autostart_enabled() -> bool {
        launch_agent_path().is_some_and(|p| p.is_file())
    }

    pub fn set_autostart_enabled(enabled: bool) -> Result<bool, String> {
        let path = launch_agent_path().ok_or_else(|| "cannot resolve home directory".to_string())?;
        if enabled {
            let exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir).map_err(|e| format!("create LaunchAgents dir failed: {e}"))?;
            }
            fs::write(&path, render_launch_agent_plist(&exe))
                .map_err(|e| format!("write LaunchAgent plist failed: {e}"))?;
        } else if path.exists() {
            fs::remove_file(&path).map_err(|e| format!("remove LaunchAgent plist failed: {e}"))?;
        }
        Ok(is_autostart_enabled())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn plist_contains_label_and_escaped_exe_path() {
            let xml = render_launch_agent_plist(Path::new("/Applications/Pulse & Co/PulseSprite.app/Contents/MacOS/PulseSprite"));
            assert!(xml.contains("<string>com.pulsesprite.app</string>"));
            assert!(xml.contains("<string>/Applications/Pulse &amp; Co/PulseSprite.app/Contents/MacOS/PulseSprite</string>"));
            assert!(xml.contains("<key>RunAtLoad</key>"));
        }

        #[test]
        fn second_lock_on_same_file_is_rejected_until_first_drops() {
            let path = std::env::temp_dir().join(format!("pulsesprite_lock_test_{}", std::process::id()));
            let first = SingleInstanceGuard::acquire_at(&path).expect("first lock");
            assert!(SingleInstanceGuard::acquire_at(&path).is_none());
            drop(first);
            assert!(SingleInstanceGuard::acquire_at(&path).is_some());
            let _ = fs::remove_file(&path);
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod imp {
    pub struct SingleInstanceGuard;

    impl SingleInstanceGuard {
        pub fn acquire() -> Option<Self> {
            Some(Self)
        }
    }

    pub fn is_autostart_enabled() -> bool {
        false
    }

    pub fn set_autostart_enabled(_enabled: bool) -> Result<bool, String> {
        Err("Autostart is only supported on Windows and macOS".to_string())
    }
}

pub use imp::{is_autostart_enabled, set_autostart_enabled, SingleInstanceGuard};
