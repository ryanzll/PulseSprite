use crate::i18n::{self, AppLanguage};
use pulsesprite_core::RgbaImage;
use std::sync::mpsc::Receiver;

#[derive(Debug, Clone)]
pub enum PetWindowCommand {
    SetVisible(bool),
    UpdateFrame { rgba: RgbaImage, opacity: u8 },
    SetClickThrough(bool),
    SetMenuState {
        click_through: bool,
        show_metrics: bool,
        size_px: u32,
    },
    SetLanguage(AppLanguage),
    ResetPosition,
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PetWindowEvent {
    PositionChanged(i32, i32),
    OpenSettings,
    ToggleClickThrough,
    ToggleShowMetrics,
    SetSize(u32),
    Hide,
}

#[derive(Debug, Clone)]
pub struct PetWindowInit {
    pub visible: bool,
    pub click_through: bool,
    pub show_metrics: bool,
    pub size_px: u32,
    pub opacity: u8,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub language: AppLanguage,
}

/// Clamps window top-left coordinate so at least the full widget remains visible inside virtual desktop bounds.
pub fn clamp_pet_position(
    x: i32,
    y: i32,
    win_w: i32,
    win_h: i32,
    bounds: (i32, i32, i32, i32),
) -> (i32, i32) {
    let (bx, by, bw, bh) = bounds;
    let max_x = (bx + bw - win_w.max(1)).max(bx);
    let max_y = (by + bh - win_h.max(1)).max(by);
    (x.clamp(bx, max_x), y.clamp(by, max_y))
}

#[cfg(windows)]
#[path = "windows.rs"]
mod imp;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod imp;

#[cfg(not(any(windows, target_os = "macos")))]
#[path = "other.rs"]
mod imp;

pub use imp::PetWindowHandle;

#[cfg(test)]
mod tests {
    use super::clamp_pet_position;

    #[test]
    fn clamps_offscreen_coordinates_back_into_bounds() {
        let bounds = (0, 0, 1920, 1080);
        assert_eq!(clamp_pet_position(-100, -50, 128, 110, bounds), (0, 0));
        assert_eq!(
            clamp_pet_position(2500, 1800, 128, 110, bounds),
            (1920 - 128, 1080 - 110)
        );
        assert_eq!(clamp_pet_position(800, 400, 128, 110, bounds), (800, 400));
    }
}
