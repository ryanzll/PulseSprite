use crate::config::FloatingPetConfig;
use crate::i18n::{self};
use crate::pet_window::PetWindowCommand;
use pulsesprite_core::{
    render_pet_canvas, select_pet_metrics, PetRenderOptions, RgbaImage,
};
use crate::state::{trace_clock_ms, trace_enabled, AppSharedState};

impl AppSharedState {
    pub fn send_pet_command(&self, cmd: PetWindowCommand) {
        let guard = self.pet_window.lock().unwrap();
        if let Some(handle) = guard.as_ref() {
            handle.send(cmd);
        }
    }

    fn compose_pet_frame(&self, tick_scene: bool) -> (RgbaImage, u8) {
        let (pet_cfg, all_overrides) = {
            let cfg = self.config.lock().unwrap();
            (cfg.pet.clone(), cfg.scene_overrides.clone())
        };
        if tick_scene {
            self.advance_scene_clock();
        }

        let profile = self.resolver.lock().unwrap().profile().clone();
        let snap_opt = self.snapshot.lock().unwrap().clone();

        let (scene_canvas, _scene_alert, _scene_hot, active_comp) = {
            let pack = self.pack.lock().unwrap();
            let pack_id = pack.manifest.id.clone();
            if let Some(ref loaded_scene) = pack.scene {
                let ov = all_overrides.get(&pack_id);
                let mut rt = self.scene_runtime.lock().unwrap();
                // Time is fed through `advance_scene_clock`; the render only reads it.
                let res = rt.render_scene(loaded_scene, ov, snap_opt.as_ref(), 0);
                if trace_enabled() {
                    eprintln!(
                        "[tray-trace] t={}ms pet={:?}",
                        trace_clock_ms(),
                        res.layer_frame_indices
                    );
                }
                (res.image, res.is_alert, res.is_hot, res.active_composites)
            } else {
                // A pack without scene layers has nothing to draw for the desktop sprite.
                let img = RgbaImage::new_transparent(32, 32);
                (img, false, false, Vec::new())
            }
        };

        *self.active_composites.lock().unwrap() = active_comp;

        let opts = PetRenderOptions {
            sprite_px: pet_cfg.size_px,
            dpi: self.dpi,
            show_metrics: pet_cfg.show_metrics,
            is_alert: false,
            is_hot: false,
            alert_label: None,
        };
        let chips = select_pet_metrics(snap_opt.as_ref(), &profile, None);
        let composed = render_pet_canvas(&scene_canvas, &opts, &chips);
        *self.last_pet_frame.lock().unwrap() = Some(composed.clone());
        (composed, pet_cfg.opacity)
    }

    pub fn render_and_dispatch_pet_frame(&self) {
        let pet_enabled = self.config.lock().unwrap().pet.enabled;
        if !pet_enabled {
            *self.last_pet_frame.lock().unwrap() = None;
            return;
        }
        let (composed, opacity) = self.compose_pet_frame(true);
        self.send_pet_command(PetWindowCommand::UpdateFrame {
            rgba: composed,
            opacity,
        });
    }

    pub fn get_pet_preview_frame(&self) -> (RgbaImage, u8) {
        let pet_cfg = self.config.lock().unwrap().pet.clone();
        let paused = *self.paused.lock().unwrap();
        if pet_cfg.enabled || paused {
            if let Some(cached) = self.last_pet_frame.lock().unwrap().clone() {
                return (cached, pet_cfg.opacity);
            }
        }
        self.compose_pet_frame(true)
    }

    pub fn apply_pet_config(&self, next: FloatingPetConfig) -> FloatingPetConfig {
        let normalized = next.normalized();
        let (prev, lang) = {
            let mut cfg = self.config.lock().unwrap();
            let old = cfg.pet.clone();
            cfg.pet = normalized.clone();
            (old, cfg.language)
        };
        self.save_config_if_normal();

        let s = i18n::strings(lang);
        self.dispatch_pet_toggle_label(if normalized.enabled {
            s.menu_pet_hide
        } else {
            s.menu_pet_show
        });
        self.dispatch_pet_lock_label(if normalized.click_through {
            s.menu_pet_lock_on
        } else {
            s.menu_pet_lock_off
        });

        self.send_pet_command(PetWindowCommand::SetMenuState {
            click_through: normalized.click_through,
            show_metrics: normalized.show_metrics,
            size_px: normalized.size_px,
        });

        if prev.click_through != normalized.click_through {
            self.send_pet_command(PetWindowCommand::SetClickThrough(normalized.click_through));
        }

        if normalized.enabled {
            self.render_and_dispatch_pet_frame();
            if !prev.enabled {
                self.send_pet_command(PetWindowCommand::SetVisible(true));
            }
        } else if prev.enabled {
            self.send_pet_command(PetWindowCommand::SetVisible(false));
        }

        normalized
    }

    pub fn reset_pet_position(&self) -> FloatingPetConfig {
        let updated = {
            let mut cfg = self.config.lock().unwrap();
            cfg.pet.x = None;
            cfg.pet.y = None;
            cfg.pet.clone()
        };
        self.save_config_if_normal();
        self.send_pet_command(PetWindowCommand::ResetPosition);
        if updated.enabled {
            self.render_and_dispatch_pet_frame();
        }
        updated
    }

    pub fn update_pet_position(&self, x: i32, y: i32) {
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.pet.x = Some(x);
            cfg.pet.y = Some(y);
        }
        self.save_config_if_normal();
    }
}
