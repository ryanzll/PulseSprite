use crate::i18n::{self};
use pulsesprite_core::{
    build_fallback_pack, decode_rgba8_png,
    load_pack_from_path, scan_available_packs, BindingProfile,
    LoadedPackV2, PackSummary, RgbaImage,
    ScenePackOverride,
};
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use crate::state::AppSharedState;

const FALLBACK_PNG_BYTES: &[u8] = include_bytes!("../../icons/32x32.png");

pub(super) fn fallback_rgba_image() -> RgbaImage {
    decode_rgba8_png(FALLBACK_PNG_BYTES).unwrap_or_else(|_| RgbaImage {
        width: 16,
        height: 16,
        rgba: [56, 217, 210, 255].repeat(16 * 16),
    })
}

pub fn user_packs_dir() -> PathBuf {
    dirs::data_local_dir()
        .map(|d| d.join("PulseSprite").join("packs"))
        .unwrap_or_else(|| PathBuf::from("packs"))
}

pub fn discover_pack_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut push_unique = |p: PathBuf| {
        if !roots.iter().any(|existing| existing == &p) {
            roots.push(p);
        }
    };

    // Prioritize writable user packs dir so imported Studio .zip packs override bundled packs
    push_unique(user_packs_dir());

    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            push_unique(exe_dir.join("packs"));
            // macOS .app bundle: PulseSprite.app/Contents/{MacOS,Resources}
            push_unique(exe_dir.join("..").join("Resources").join("packs"));
            push_unique(exe_dir.join("..").join("..").join("assets").join("packs"));
            push_unique(exe_dir.join("..").join("..").join("..").join("assets").join("packs"));
            push_unique(exe_dir.join("..").join("..").join("packs"));
            push_unique(exe_dir.join("..").join("..").join("..").join("packs"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        push_unique(cwd.join("assets").join("packs"));
        push_unique(cwd.join("packs"));
    }
    roots
}

impl AppSharedState {
    pub(super) fn load_first_available(
        available: &[PackSummary],
        target_px: u32,
        fb: RgbaImage,
    ) -> LoadedPackV2 {
        for summary in available {
            if let Ok(loaded) =
                load_pack_from_path(&summary.path, target_px, fb.clone())
            {
                return loaded;
            }
        }
        build_fallback_pack(target_px, fb)
    }

    pub fn rescan_and_reload(&self, app: &AppHandle, target_pack_path: Option<&Path>) -> Result<PackSummary, String> {
        let roots = discover_pack_roots();
        let scanned = scan_available_packs(&roots);
        *self.available_packs.lock().unwrap() = scanned.clone();

        let fb = fallback_rgba_image();
        let desired_path: Option<PathBuf> = target_pack_path
            .map(Path::to_path_buf)
            .or_else(|| {
                let cur = self.pack.lock().unwrap().pack_path.clone();
                if cur.exists() {
                    Some(cur)
                } else {
                    scanned.first().map(|s| s.path.clone())
                }
            })
            .or_else(|| self.bench.pack_dir.clone());

        let loaded = match desired_path {
            Some(ref p) => load_pack_from_path(
                p,
                self.tray_px,
                fb.clone(),
            )?,
            None => build_fallback_pack(self.tray_px, fb),
        };

        let has_scene = loaded.scene.is_some();
        let summary = PackSummary {
            id: loaded.manifest.id.clone(),
            name: loaded.manifest.name.clone(),
            author: loaded.manifest.author.clone(),
            schema_version: loaded.manifest.schema_version,
            source_kind: loaded.source_kind.clone(),
            path: loaded.pack_path.clone(),
            has_pet: loaded.manifest.capabilities.has_pet || has_scene,
            has_scene,
            has_tray_layers: loaded.tray.is_some(),
        };

        *self.pack.lock().unwrap() = loaded;
        self.scene_tray_picks.lock().unwrap().clear();
        self.scene_runtime.lock().unwrap().reset();

        {
            let mut cfg = self.config.lock().unwrap();
            cfg.active_pack_id = Some(summary.id.clone());
            cfg.active_pack_path = Some(summary.path.to_string_lossy().to_string());
        }
        self.save_config_if_normal();

        let icon = self.current_tray_icon();
        self.dispatch_tray_icon(icon);
        self.render_and_dispatch_pet_frame();
        self.write_bench_info(app, None);
        Ok(summary)
    }

    pub fn apply_binding_profile(&self, app: &AppHandle, profile: BindingProfile) {
        self.resolver.lock().unwrap().set_profile(profile.clone());
        self.config.lock().unwrap().binding_profile = profile;
        self.save_config_if_normal();

        let snap_opt = self.snapshot.lock().unwrap().clone();
        if let Some(snap) = snap_opt {
            self.apply_telemetry_snapshot(app, snap);
        } else {
            self.render_and_dispatch_pet_frame();
        }
    }

    pub fn apply_current_pack_default_bindings(&self, app: &AppHandle) -> Result<BindingProfile, String> {
        let maybe_profile = {
            let pack = self.pack.lock().unwrap();
            pack.manifest.default_bindings.clone()
        };
        let s = i18n::strings(self.current_language());
        let profile = maybe_profile.ok_or_else(|| s.err_no_default_bindings.to_string())?;
        self.apply_binding_profile(app, profile.clone());
        Ok(profile)
    }

    pub fn save_scene_override(&self, pack_id: String, override_cfg: ScenePackOverride) {
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.scene_overrides.insert(pack_id, override_cfg);
        }
        self.save_config_if_normal();
        self.render_and_dispatch_pet_frame();
    }

    pub fn reset_scene_override(&self, pack_id: &str) {
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.scene_overrides.remove(pack_id);
        }
        self.save_config_if_normal();
        self.render_and_dispatch_pet_frame();
    }
}
