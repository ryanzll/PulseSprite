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

/// System DPI. macOS reports sizes in points, so 96 (100%) is used throughout.
pub fn system_dpi() -> u32 {
    96
}

/// Pixel size of the tray icon. macOS scales menu-bar images to ~18pt tall; a 32px source stays
/// crisp on Retina displays.
pub fn tray_icon_size() -> u32 {
    32
}

/// Opens `dir` in Finder.
pub fn open_folder(dir: &Path) -> Result<(), String> {
    std::process::Command::new("open")
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("failed to launch Finder: {e}"))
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
