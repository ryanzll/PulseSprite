pub mod availability;
pub mod bindings;
pub mod builtin_props;
pub mod compositor;
pub mod frame_sizes;
pub mod loader;
pub mod manifest;
pub mod pet_renderer;
pub mod resolver;
pub mod scene;
pub mod tray_scene;

pub use availability::{
    apply_warning_badge, collect_bound_metrics, collect_bound_metrics_for_tray, unavailable_bound_metrics, MetricHold,
    UnavailableMetric, UnavailablePolicy, HOLD_SAMPLES,
};
pub use bindings::{
    default_fill_range_for_metric, preset_by_id, preset_daily_balanced, preset_gaming_ai,
    preset_profiles, preset_quiet_office, resolve_metric, AlertRule, BindingProfile,
    BodyAnimBinding, BodyStageDef, FillGaugeBinding, FillStyle, HeldPropBinding, MoodTintBinding,
    MoodTintLevel, PropDriver, RotationSlot, TrayMode, TraySlotBindings,
};
pub use builtin_props::{builtin_prop_catalog, render_builtin_prop_frames, BuiltinPropInfo};
pub use compositor::{
    apply_mood_tint, apply_tray_fill, apply_tray_fill_animated, blend_source_over,
    decode_rgba8_png, normalize_hex_color, pad_centered, parse_hex_rgb, scale_nearest,
    LazyTrayCache, RgbaImage, tint_and_fill_body, TrayFrame, TrayFrameClock, STATE_HIDDEN, STATE_STATIC_PREFIX, TRAY_REFRESH_INTERVAL_MS,
};
pub use loader::{
    build_fallback_pack, extract_zip_entries, inspect_pack_summary, load_pack_from_path,
    scan_available_packs, LoadedPackV2, PackSummary,
};
pub use frame_sizes::{bake_frames, select_variant, SizeMatch, SizedFrameCache};
pub use tray_scene::{ComposerLayerInput, LoadedTray, TrayComposer, TrayLayerDef};
pub use manifest::{parse_manifest_json, FrameDef, PackCapabilities, PackManifestV2, TraySection};
pub use pet_renderer::{
    measure_bitmap_text, render_pet_canvas, render_pet_frame, rgba_to_premultiplied_bgra,
    select_pet_metrics, PetMetricChip, PetRenderOptions,
};
pub use resolver::{BindingResolver, HysteresisChannel, ResolvedVisual};
pub use scene::{
    apply_custom_tint_stops, apply_custom_tint_stops_with_mode, apply_palette_tint, eval_speed_stops,
    upgrade_embedded_layer_tints, validate_scene_def, CompositeCondition, CompositeMatchMode,
    CompositeRuleDef, ConditionOp, LayerPlaybackMode, LayerStageDef, LoadedScene, AnimationDef, SceneDef,
    SceneFrameResult, SceneLayerDef, SceneLayerKind, SceneLayerOverride, ScenePackOverride,
    SceneRuntime, SceneStageOverrideDef, SpeedStopDef, TintCurveMode, TintPalette, TintStopDef,
};
