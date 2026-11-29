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

#[cfg(not(windows))]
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
        Err("Autostart registry helper is only supported on Windows".to_string())
    }
}

pub use imp::{is_autostart_enabled, set_autostart_enabled, SingleInstanceGuard};
