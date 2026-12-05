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

pub fn system_dpi() -> u32 {
    96
}

pub fn tray_icon_size() -> u32 {
    16
}

pub fn open_folder(_dir: &std::path::Path) -> Result<(), String> {
    Ok(())
}
