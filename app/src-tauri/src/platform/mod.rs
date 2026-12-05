//! OS integration that differs per platform: autostart, single-instance guard, display scaling
//! and opening folders. Each OS file exports the same function set.

#[cfg(windows)]
#[path = "windows.rs"]
mod imp;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod imp;

#[cfg(not(any(windows, target_os = "macos")))]
#[path = "other.rs"]
mod imp;

pub use imp::{
    is_autostart_enabled, open_folder, set_autostart_enabled, system_dpi, tray_icon_size,
    SingleInstanceGuard,
};
