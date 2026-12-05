use pulsesprite_core::{
    apply_warning_badge,
    tint_and_fill_body, RgbaImage,
};
use std::time::Instant;
use tauri::image::Image;
use crate::state::{trace_clock_ms, trace_enabled, AppSharedState};

impl AppSharedState {
    /// The pack defines tray layers (animated tray body). Otherwise the tray is the app icon.
    pub fn has_tray_layers(&self) -> bool {
        self.pack.lock().unwrap().tray.is_some()
    }

    /// The tray icon for the current frame index (no animation advance).
    pub fn current_tray_icon(&self) -> Image<'static> {
        let img = self.current_tray_rgba();
        Image::new_owned(img.rgba, img.width, img.height)
    }

    /// Advances the tray animation by the shared scene clock; returns the new icon only when the
    /// frame shown by some tray layer actually changed (or `None` for the static app icon).
    pub fn tick_tray_icon(&self) -> Option<Image<'static>> {
        if !self.has_tray_layers() {
            return None;
        }
        self.advance_scene_clock();
        let picks = self.scene_tray_frames()?;
        if trace_enabled() {
            let vis = self.active_visual.lock().unwrap();
            eprintln!(
                "[tray-trace] t={}ms tray={:?} mood={:?} tint={:?}@{:.2} fill={:?}/{}",
                trace_clock_ms(),
                picks,
                vis.mood_tint,
                vis.tint_color,
                vis.tint_strength,
                vis.fill_style,
                vis.fill_level
            );
        }
        {
            let mut last = self.scene_tray_picks.lock().unwrap();
            if *last == picks {
                return None;
            }
            *last = picks.clone();
        }
        let img = self.render_tray_layers(&picks);
        Some(Image::new_owned(img.rgba, img.width, img.height))
    }

    /// Moves the shared scene clock to now. The desktop sprite and the scene-driven tray both read
    /// frames from the same clock, so they stay in lockstep and the clock keeps running when the
    /// desktop sprite window is off. Paused time is not counted.
    pub(super) fn advance_scene_clock(&self) {
        let paused = *self.paused.lock().unwrap();
        let now = Instant::now();
        let dt_ms = {
            let mut last = self.last_scene_tick.lock().unwrap();
            let dt = now.duration_since(*last).as_secs_f64() * 1000.0;
            *last = now;
            dt.clamp(0.0, 500.0)
        };
        if !paused {
            self.scene_runtime.lock().unwrap().advance_clock(dt_ms);
        }
    }

    /// Frame of every tray layer, or `None` when the pack has no tray layers.
    fn scene_tray_frames(&self) -> Option<Vec<Option<usize>>> {
        let pack = self.pack.lock().unwrap();
        let tray = pack.tray.as_ref()?;
        let overrides = self
            .config
            .lock()
            .unwrap()
            .scene_overrides
            .get(&pack.manifest.id)
            .cloned();
        let snap = self.snapshot.lock().unwrap().clone();
        let mut rt = self.scene_runtime.lock().unwrap();
        Some(rt.tray_layer_frames(tray, overrides.as_ref(), snap.as_ref()))
    }

    /// Composes the tray layers showing `picks`, applies the tray overlays (mood tint, fill gauge)
    /// and the unavailable-metric badge.
    fn render_tray_layers(&self, picks: &[Option<usize>]) -> RgbaImage {
        let vis = self.active_visual.lock().unwrap().clone();
        let strength_pct = (vis.tint_strength * 100.0).round().clamp(0.0, 100.0) as u8;
        let mut pack = self.pack.lock().unwrap();
        let Some(tray) = pack.tray.as_mut() else {
            return RgbaImage::new_transparent(1, 1);
        };
        let body = tray.composer.compose(picks).clone();
        let phase = picks.iter().flatten().next().copied().unwrap_or(0);
        let img = tint_and_fill_body(
            &body,
            vis.mood_tint,
            vis.tint_color.as_deref(),
            strength_pct,
            vis.fill_style,
            vis.fill_level,
            &vis.fill_color,
            phase,
        );
        self.with_unavailable_badge(img)
    }

    fn with_unavailable_badge(&self, img: RgbaImage) -> RgbaImage {
        if self.unavailable.lock().unwrap().is_empty() {
            img
        } else {
            apply_warning_badge(&img)
        }
    }

    /// The icon the tray currently shows (same composition as the real tray icon).
    pub fn current_tray_rgba(&self) -> RgbaImage {
        if self.has_tray_layers() {
            let picks = self.scene_tray_picks.lock().unwrap().clone();
            self.render_tray_layers(&picks)
        } else {
            let icon = self.pack.lock().unwrap().tray_icon.clone();
            self.with_unavailable_badge(icon)
        }
    }
}
