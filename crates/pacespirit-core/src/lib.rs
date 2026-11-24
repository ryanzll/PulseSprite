pub mod bindings;
pub mod builtin_props;
pub mod compositor;
pub mod loader;
pub mod manifest;
pub mod pet_renderer;
pub mod resolver;
pub mod scene;

pub use bindings::{
    preset_by_id, preset_daily_balanced, preset_gaming_ai, preset_profiles, preset_quiet_office,
    resolve_metric, AlertRule, BindingProfile, BodyAnimBinding, HeldPropBinding, MoodTintBinding,
    MoodTintLevel, PropDriver, RotationSlot, TrayMode, TraySlotBindings,
};
pub use builtin_props::{builtin_prop_catalog, render_builtin_prop_frames, BuiltinPropInfo};
pub use compositor::{
    apply_mood_tint, blend_source_over, decode_rgba8_png, pad_centered, scale_nearest,
    FrameScheduler, LazyTrayCache, RgbaImage, TrayFrame,
};
pub use loader::{
    build_fallback_pack, extract_zip_entries, inspect_pack_summary, load_pack_from_path,
    scan_available_packs, LoadedPackV2, PackSummary,
};
pub use manifest::{parse_manifest_json, FrameDef, PackCapabilities, PackManifestV2, PropDef, StateDef, TraySection};
pub use pet_renderer::{
    measure_bitmap_text, render_pet_canvas, render_pet_frame, rgba_to_premultiplied_bgra,
    select_pet_metrics, PetMetricChip, PetRenderOptions,
};
pub use resolver::{BindingResolver, HysteresisChannel, ResolvedVisual};
pub use scene::{
    apply_custom_tint_stops, apply_palette_tint, validate_scene_def, CompositeCondition,
    CompositeMatchMode, CompositeRuleDef, ConditionOp, LayerPlaybackMode, LayerStageDef,
    LoadedScene, SceneDef, SceneFrameResult, SceneLayerDef, SceneLayerOverride, ScenePackOverride,
    SceneRuntime, TintPalette, TintStopDef,
};
