use super::*;
use crate::compositor::RgbaImage;
use crate::manifest::FrameDef;
use crate::availability::UnavailablePolicy;
use pulsesprite_telemetry::{RawTelemetrySample, TelemetrySnapshot};
use std::collections::HashMap;

fn make_snap(cpu: f64, mem: f64, temp_cpu: f64) -> TelemetrySnapshot {
    TelemetrySnapshot::from_raw(RawTelemetrySample {
        timestamp: 1,
        platform: "windows".into(),
        elevated: false,
        cpu_usage: Some((cpu, "test".into())),
        gpu_usage: Some((10.0, "test".into())),
        memory: Some((mem * 163.84, 16384.0, mem, "test".into())),
        disk_usage: None,
        disk_read_mbps: None,
        disk_write_mbps: None,
        net_rx_kbps: None,
        net_tx_kbps: None,
        net_total_mbps: None,
        battery: None,
        temperatures: vec![],
        temp_cpu_c: Some((temp_cpu, "test".into())),
        temp_gpu_c: None,
        fans: vec![],
        fan_cpu_rpm: None,
        fan_sys_rpm: None,
        diagnostics: vec![],
    })
}

fn solid_img(w: u32, h: u32, rgba: [u8; 4]) -> RgbaImage {
    let mut img = RgbaImage::new_transparent(w, h);
    for y in 0..h {
        for x in 0..w {
            img.set_pixel(x, y, rgba);
        }
    }
    img
}

#[test]
fn level_frame_and_composite_rules_control_layer_visibility() {
    let def = SceneDef {
        width: 64,
        height: 64,
        layers: vec![
            SceneLayerDef {
                id: "hero".into(),
                name: "Hero".into(),
                kind: SceneLayerKind::Sprite,
                target_layer_id: None,
                animation: None,
                enabled: true,
                x: 0,
                y: 0,
                scale: 1.0,
                z_index: 0,
                opacity: 1.0,
                frames: vec![FrameDef::Simple("h1.png".into())],
                metric: Some("cpu.usage".into()),
                playback: LayerPlaybackMode::Speed,
                speed_range: [1.0, 3.0],
            fps_range: None,
                level_range: [0.0, 100.0],
                visible_gte: None,
                visible_lte: None,
                only_when_composite: false,
                tint_metric: Some("temp.cpu".into()),
                tint_palette: TintPalette::Thermal,
                tint_range: [45.0, 85.0],
                tint_stops: vec![],
                stages: vec![],
                opacity_metric: None,
                opacity_metric_range: [0.0, 100.0],
                opacity_output_range: [0.2, 1.0],
            },
            SceneLayerDef {
                id: "sweat".into(),
                name: "Sweat".into(),
                kind: SceneLayerKind::Sprite,
                target_layer_id: None,
                animation: None,
                enabled: true,
                x: 40,
                y: 4,
                scale: 1.0,
                z_index: 1,
                opacity: 1.0,
                frames: vec![
                    FrameDef::Simple("s1.png".into()),
                    FrameDef::Simple("s2.png".into()),
                ],
                metric: Some("mem.usage".into()),
                playback: LayerPlaybackMode::LevelFrame,
                speed_range: [1.0, 1.0],
            fps_range: None,
                level_range: [50.0, 100.0],
                visible_gte: Some(60.0),
                visible_lte: None,
                only_when_composite: false,
                tint_metric: None,
                tint_palette: TintPalette::None,
                tint_range: [0.0, 100.0],
                tint_stops: vec![],
                stages: vec![],
                opacity_metric: None,
                opacity_metric_range: [0.0, 100.0],
                opacity_output_range: [0.2, 1.0],
            },
            SceneLayerDef {
                id: "fire".into(),
                name: "Fire".into(),
                kind: SceneLayerKind::Sprite,
                target_layer_id: None,
                animation: None,
                enabled: true,
                x: 8,
                y: 8,
                scale: 1.0,
                z_index: 2,
                opacity: 1.0,
                frames: vec![FrameDef::Simple("f1.png".into())],
                metric: None,
                playback: LayerPlaybackMode::Loop,
                speed_range: [1.0, 1.0],
            fps_range: None,
                level_range: [0.0, 100.0],
                visible_gte: None,
                visible_lte: None,
                only_when_composite: true,
                tint_metric: None,
                tint_palette: TintPalette::None,
                tint_range: [0.0, 100.0],
                tint_stops: vec![],
                stages: vec![],
                opacity_metric: None,
                opacity_metric_range: [0.0, 100.0],
                opacity_output_range: [0.2, 1.0],
            },
        ],
        composite_rules: vec![CompositeRuleDef {
            id: "burn".into(),
            name: "满载着火".into(),
            enabled: true,
            match_mode: CompositeMatchMode::All,
            conditions: vec![
                CompositeCondition {
                    metric: "cpu.usage".into(),
                    op: ConditionOp::Gte,
                    value: 80.0,
                },
                CompositeCondition {
                    metric: "temp.cpu".into(),
                    op: ConditionOp::Gte,
                    value: 80.0,
                },
            ],
            show_layers: vec!["fire".into()],
            hide_layers: vec![],
            override_tint: None,
            trigger_alert_halo: true,
        }],
    };

    let mut layer_frames = HashMap::new();
    layer_frames.insert("hero".into(), vec![(solid_img(16, 16, [40, 210, 200, 255]), 300)]);
    layer_frames.insert(
        "sweat".into(),
        vec![
            (solid_img(8, 8, [80, 160, 255, 255]), 300),
            (solid_img(8, 8, [0, 80, 255, 255]), 300),
        ],
    );
    layer_frames.insert("fire".into(), vec![(solid_img(8, 8, [255, 70, 20, 255]), 200)]);

    let loaded = LoadedScene::new(def, layer_frames);
    let mut rt = SceneRuntime::default();

    // Low load: sweat hidden, fire hidden
    let r1 = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 35.0, 40.0)), 100);
    assert_eq!(r1.image.get_pixel(40, 4), [0, 0, 0, 0]);
    assert_eq!(r1.image.get_pixel(8, 8), [40, 210, 200, 255]);
    assert!(!r1.is_alert);

    // High mem -> sweat shows frame 1 (dark blue); CPU+Temp>=80 -> fire shows + alert halo
    let r2 = rt.render_scene(&loaded, None, Some(&make_snap(90.0, 95.0, 86.0)), 100);
    assert_eq!(r2.image.get_pixel(40, 4), [0, 80, 255, 255]);
    assert_eq!(r2.image.get_pixel(8, 8), [255, 70, 20, 255]);
    assert!(r2.is_alert);
    assert!(r2.is_hot);
    assert_eq!(r2.active_composites, vec!["满载着火".to_string()]);

    // Client basic override disables sweat layer and changes hero tint to NeonPurple
    let mut ov_map = HashMap::new();
    ov_map.insert(
        "sweat".to_string(),
        SceneLayerOverride {
            enabled: Some(false),
            ..Default::default()
        },
    );
    ov_map.insert(
        "hero".to_string(),
        SceneLayerOverride {
            tint_palette: Some(TintPalette::NeonPurple),
            ..Default::default()
        },
    );
    let ov = ScenePackOverride {
        layer_overrides: ov_map,
        composite_enabled: HashMap::new(),
    };
    let r3 = rt.render_scene(&loaded, Some(&ov), Some(&make_snap(50.0, 95.0, 82.0)), 100);
    assert_eq!(r3.image.get_pixel(40, 4), [0, 0, 0, 0]);
    assert!(r3.image.get_pixel(0, 0)[0] > 40);
}

#[test]
fn palette_tint_preserves_dark_outline() {
    let mut img = RgbaImage::new_transparent(2, 1);
    img.set_pixel(0, 0, [18, 22, 34, 255]);
    img.set_pixel(1, 0, [50, 220, 210, 255]);
    let tinted = apply_palette_tint(&img, TintPalette::AlertRed, 1.0);
    assert_eq!(tinted.get_pixel(0, 0), [18, 22, 34, 255]);
    assert!(tinted.get_pixel(1, 0)[0] > 140);
}

#[test]
fn stage_anim_and_dynamic_opacity_drive_layer_output() {
    let def = SceneDef {
        width: 32,
        height: 32,
        layers: vec![
            SceneLayerDef {
                id: "sweat_stages".into(),
                name: "Sweat Stages".into(),
                kind: SceneLayerKind::Sprite,
                target_layer_id: None,
                animation: None,
                enabled: true,
                x: 0,
                y: 0,
                scale: 1.0,
                z_index: 0,
                opacity: 1.0,
                frames: vec![
                    FrameDef::Simple("low_1.png".into()),
                    FrameDef::Simple("low_2.png".into()),
                    FrameDef::Simple("high_1.png".into()),
                    FrameDef::Simple("high_2.png".into()),
                ],
                metric: Some("temp.cpu".into()),
                playback: LayerPlaybackMode::StageAnim,
                speed_range: [1.0, 1.0],
            fps_range: None,
                level_range: [0.0, 100.0],
                visible_gte: None,
                visible_lte: None,
                only_when_composite: false,
                tint_metric: None,
                tint_palette: TintPalette::None,
                tint_range: [0.0, 100.0],
                tint_stops: vec![],
                stages: vec![
                    LayerStageDef {
                        name: "少汗".into(),
                        min_value: 50.0,
                        frame_start: 0,
                        frame_count: 2,
                        fps: Some(5.0),
                    },
                    LayerStageDef {
                        name: "大汗".into(),
                        min_value: 75.0,
                        frame_start: 2,
                        frame_count: 2,
                        fps: Some(10.0),
                    },
                    LayerStageDef {
                        name: "待加帧".into(),
                        min_value: 95.0,
                        frame_start: 4,
                        frame_count: 0,
                        fps: Some(5.0),
                    },
                ],
                opacity_metric: None,
                opacity_metric_range: [0.0, 100.0],
                opacity_output_range: [0.2, 1.0],
            },
            SceneLayerDef {
                id: "fade_in".into(),
                name: "Fade In".into(),
                kind: SceneLayerKind::Sprite,
                target_layer_id: None,
                animation: None,
                enabled: true,
                x: 10,
                y: 0,
                scale: 1.0,
                z_index: 1,
                opacity: 1.0,
                frames: vec![FrameDef::Simple("fi.png".into())],
                metric: None,
                playback: LayerPlaybackMode::Loop,
                speed_range: [1.0, 1.0],
            fps_range: None,
                level_range: [0.0, 100.0],
                visible_gte: None,
                visible_lte: None,
                only_when_composite: false,
                tint_metric: None,
                tint_palette: TintPalette::None,
                tint_range: [0.0, 100.0],
                tint_stops: vec![],
                stages: vec![],
                opacity_metric: Some("mem.usage".into()),
                opacity_metric_range: [20.0, 80.0],
                opacity_output_range: [0.0, 1.0],
            },
            SceneLayerDef {
                id: "fade_out".into(),
                name: "Fade Out".into(),
                kind: SceneLayerKind::Sprite,
                target_layer_id: None,
                animation: None,
                enabled: true,
                x: 20,
                y: 0,
                scale: 1.0,
                z_index: 2,
                opacity: 1.0,
                frames: vec![FrameDef::Simple("fo.png".into())],
                metric: None,
                playback: LayerPlaybackMode::Loop,
                speed_range: [1.0, 1.0],
            fps_range: None,
                level_range: [0.0, 100.0],
                visible_gte: None,
                visible_lte: None,
                only_when_composite: false,
                tint_metric: None,
                tint_palette: TintPalette::None,
                tint_range: [0.0, 100.0],
                tint_stops: vec![],
                stages: vec![],
                opacity_metric: Some("mem.usage".into()),
                opacity_metric_range: [20.0, 80.0],
                opacity_output_range: [1.0, 0.2],
            },
        ],
        composite_rules: vec![],
    };
    assert!(validate_scene_def(&def).is_ok());

    let mut layer_frames = HashMap::new();
    layer_frames.insert(
        "sweat_stages".into(),
        vec![
            (solid_img(4, 4, [60, 160, 255, 255]), 200),
            (solid_img(4, 4, [90, 180, 255, 255]), 200),
            (solid_img(4, 4, [255, 80, 20, 255]), 200),
            (solid_img(4, 4, [255, 40, 10, 255]), 200),
        ],
    );
    layer_frames.insert("fade_in".into(), vec![(solid_img(4, 4, [10, 220, 80, 255]), 200)]);
    layer_frames.insert("fade_out".into(), vec![(solid_img(4, 4, [200, 200, 40, 255]), 200)]);

    let loaded = LoadedScene::new(def, layer_frames);
    let mut rt = SceneRuntime::default();

    // Below lowest threshold (temp=40 < 50): sweat_stages hidden; mem=20 -> fade_in alpha=0, fade_out alpha=255
    let r0 = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 20.0, 40.0)), 50);
    assert_eq!(r0.image.get_pixel(0, 0), [0, 0, 0, 0]);
    assert_eq!(r0.image.get_pixel(10, 0)[3], 0);
    assert_eq!(r0.image.get_pixel(20, 0)[3], 255);

    // Stage 1 (temp=60 in 50..75): blue slice; mem=50 -> fade_in alpha~128, fade_out alpha~153
    let r1 = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 50.0, 60.0)), 50);
    assert_eq!(r1.image.get_pixel(0, 0), [60, 160, 255, 255]);
    let a_in = r1.image.get_pixel(10, 0)[3];
    let a_out = r1.image.get_pixel(20, 0)[3];
    assert!(a_in > 110 && a_in < 145, "expected mid fade-in alpha, got {a_in}");
    assert!(a_out > 135 && a_out < 170, "expected mid fade-out alpha, got {a_out}");

    // Advance time inside Stage 1 to hit frame 1 of low slice
    let r1b = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 50.0, 60.0)), 210);
    assert_eq!(r1b.image.get_pixel(0, 0), [90, 180, 255, 255]);

    // Stage 2 (temp=80 >= 75, fps=10 -> 100ms per frame): orange/red slice; mem=80 -> fade_in=255, fade_out~51
    let r2 = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 80.0, 80.0)), 10);
    assert!(r2.image.get_pixel(0, 0)[0] == 255);
    assert_eq!(r2.image.get_pixel(10, 0)[3], 255);
    let a_out2 = r2.image.get_pixel(20, 0)[3];
    assert!(a_out2 >= 45 && a_out2 <= 56, "expected ~0.2 alpha (51), got {a_out2}");

    // Empty stage (temp=98 >= 95, frame_count=0) renders safely as transparent without panicking
    let r3 = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 80.0, 98.0)), 10);
    assert_eq!(r3.image.get_pixel(0, 0), [0, 0, 0, 0]);
}

#[test]
fn custom_tint_stops_and_inherited_tint_range_work_correctly() {
    let mut img = RgbaImage::new_transparent(2, 1);
    img.set_pixel(0, 0, [20, 24, 38, 255]); // dark outline preserved
    img.set_pixel(1, 0, [100, 100, 100, 255]); // neutral gray interior

    let stops = vec![
        TintStopDef {
            value: 20.0,
            color: "#00ff00".into(),
            strength: 0.0,
        },
        TintStopDef {
            value: 60.0,
            color: "#0000ff".into(),
            strength: 0.5,
        },
        TintStopDef {
            value: 90.0,
            color: "#ff0000".into(),
            strength: 1.0,
        },
    ];

    // Below min stop -> strength 0.0 leaves pixel unchanged
    let below = apply_custom_tint_stops(&img, &stops, 10.0);
    assert_eq!(below.get_pixel(0, 0), [20, 24, 38, 255]);
    assert_eq!(below.get_pixel(1, 0), [100, 100, 100, 255]);

    // Midpoint between 60 (#0000ff, 0.5) and 90 (#ff0000, 1.0) at 75 -> target ~ [127.5, 0, 127.5], strength 0.75
    let mid = apply_custom_tint_stops(&img, &stops, 75.0);
    assert_eq!(mid.get_pixel(0, 0), [20, 24, 38, 255]);
    let p = mid.get_pixel(1, 0);
    assert!(p[0] > 110 && p[2] > 110 && p[1] < 35, "unexpected mid RGB: {:?}", p);

    // Above max stop -> pure red (luminance-preserving)
    let high = apply_custom_tint_stops(&img, &stops, 100.0);
    let hp = high.get_pixel(1, 0);
    assert!(hp[0] >= 200 && hp[1] <= 10 && hp[2] <= 10 && hp[3] == 255, "unexpected high RGB: {hp:?}");

    // Inherited tint_metric (None) uses tint_range [40, 80] rather than level_range [0, 100]
    let def = SceneDef {
        width: 32,
        height: 32,
        layers: vec![
            SceneLayerDef {
                id: "custom_layer".into(),
                name: "Custom".into(),
                kind: SceneLayerKind::Sprite,
                target_layer_id: None,
                animation: None,
                enabled: true,
                x: 0,
                y: 0,
                scale: 1.0,
                z_index: 0,
                opacity: 1.0,
                frames: vec![FrameDef::Simple("c.png".into())],
                metric: Some("cpu.usage".into()),
                playback: LayerPlaybackMode::Loop,
                speed_range: [1.0, 1.0],
            fps_range: None,
                level_range: [0.0, 100.0],
                visible_gte: None,
                visible_lte: None,
                only_when_composite: false,
                tint_metric: None,
                tint_palette: TintPalette::Custom,
                tint_range: [40.0, 80.0],
                tint_stops: stops,
                stages: vec![],
                opacity_metric: None,
                opacity_metric_range: [0.0, 100.0],
                opacity_output_range: [0.2, 1.0],
            },
            SceneLayerDef {
                id: "inherited_builtin".into(),
                name: "Inherited Builtin".into(),
                kind: SceneLayerKind::Sprite,
                target_layer_id: None,
                animation: None,
                enabled: true,
                x: 4,
                y: 0,
                scale: 1.0,
                z_index: 1,
                opacity: 1.0,
                frames: vec![FrameDef::Simple("b.png".into())],
                metric: Some("cpu.usage".into()),
                playback: LayerPlaybackMode::Loop,
                speed_range: [1.0, 1.0],
            fps_range: None,
                level_range: [0.0, 100.0],
                visible_gte: None,
                visible_lte: None,
                only_when_composite: false,
                tint_metric: None,
                tint_palette: TintPalette::AlertRed,
                tint_range: [80.0, 100.0],
                tint_stops: vec![],
                stages: vec![],
                opacity_metric: None,
                opacity_metric_range: [0.0, 100.0],
                opacity_output_range: [0.2, 1.0],
            },
        ],
        composite_rules: vec![],
    };
    assert!(validate_scene_def(&def).is_ok());

    let json = serde_json::to_string(&def).unwrap();
    let roundtrip: SceneDef = serde_json::from_str(&json).unwrap();
    assert_eq!(roundtrip.layers[0].tint_palette, TintPalette::Custom);
    assert_eq!(roundtrip.layers[0].tint_stops.len(), 3);

    let mut layer_frames = HashMap::new();
    layer_frames.insert("custom_layer".into(), vec![(solid_img(2, 2, [100, 100, 100, 255]), 200)]);
    layer_frames.insert(
        "inherited_builtin".into(),
        vec![(solid_img(2, 2, [100, 100, 100, 255]), 200)],
    );
    let loaded = LoadedScene::new(roundtrip, layer_frames);
    let mut rt = SceneRuntime::default();

    // cpu=60 -> custom_layer matches stop(60) = #0000ff @ 0.5; inherited_builtin (<80) has 0 tint
    let out = rt.render_scene(&loaded, None, Some(&make_snap(60.0, 50.0, 45.0)), 50);
    let c_px = out.image.get_pixel(0, 0);
    assert!(c_px[2] > 160 && c_px[0] < 60, "expected blue tint at cpu=60, got {:?}", c_px);
    assert_eq!(out.image.get_pixel(4, 0), [100, 100, 100, 255]);

    // Fallback sensor (fan.cpu unavailable -> temp.cpu=90 -> ratio ~0.818) drives speed scaling properly
    let fan_def = SceneDef {
        width: 32,
        height: 32,
        layers: vec![SceneLayerDef {
            id: "pinwheel".into(),
            name: "Pinwheel".into(),
            kind: SceneLayerKind::Sprite,
            target_layer_id: None,
            animation: None,
            enabled: true,
            x: 0,
            y: 0,
            scale: 1.0,
            z_index: 0,
            opacity: 1.0,
            frames: vec![
                FrameDef::Simple("p1.png".into()),
                FrameDef::Simple("p2.png".into()),
            ],
            metric: Some("temp.cpu".into()),
            playback: LayerPlaybackMode::Speed,
            speed_range: [0.5, 4.0],
            fps_range: None,
            level_range: [0.0, 110.0],
            visible_gte: None,
            visible_lte: None,
            only_when_composite: false,
            tint_metric: None,
            tint_palette: TintPalette::None,
            tint_range: [45.0, 85.0],
            tint_stops: vec![],
            stages: vec![],
            opacity_metric: None,
            opacity_metric_range: [0.0, 100.0],
            opacity_output_range: [0.2, 1.0],
        }],
        composite_rules: vec![],
    };
    let mut fan_frames = HashMap::new();
    fan_frames.insert(
        "pinwheel".into(),
        vec![
            (solid_img(4, 4, [10, 200, 250, 255]), 200),
            (solid_img(4, 4, [250, 180, 20, 255]), 200),
        ],
    );
    let loaded_fan = LoadedScene::new(fan_def, fan_frames);
    let mut fan_rt = SceneRuntime::default();
    // With temp.cpu=90 (ratio ~0.818 -> speed ~3.36x), dt=80ms advances ~269ms -> enters frame 1!
    let fan_out = fan_rt.render_scene(&loaded_fan, None, Some(&make_snap(20.0, 50.0, 90.0)), 80);
    assert_eq!(fan_out.image.get_pixel(0, 0), [250, 180, 20, 255]);

    // Test cross-metric normalized override + custom stage_min_values + tint_stops override
    let mut ov = ScenePackOverride::default();
    ov.layer_overrides.insert(
        "pinwheel".into(),
        SceneLayerOverride {
            metric: Some(Some("cpu.usage".into())),
            speed_range: Some([2.0, 6.0]),
            tint_palette: Some(TintPalette::Custom),
            tint_stops: Some(vec![
                TintStopDef {
                    value: 0.0,
                    color: "#00ff00".into(),
                    strength: 0.0,
                },
                TintStopDef {
                    value: 100.0,
                    color: "#ff0000".into(),
                    strength: 1.0,
                },
            ]),
            use_normalized: Some(true),
            ..Default::default()
        },
    );
    let mut ov_rt = SceneRuntime::default();
    // cpu=100 -> tint_stops evaluates at 100% -> pure red
    let ov_out = ov_rt.render_scene(&loaded_fan, Some(&ov), Some(&make_snap(100.0, 50.0, 50.0)), 0);
    let op = ov_out.image.get_pixel(0, 0);
    assert!(op[0] >= 200 && op[1] <= 10 && op[2] <= 10 && op[3] == 255, "unexpected ov red: {op:?}");

    // Verify SceneLayerOverride::default() skips serializing all None fields,
    // "__none__" unbinds a layer metric, and fps_range overrides LayerPlaybackMode::Speed.
    let empty_json = serde_json::to_string(&SceneLayerOverride::default()).unwrap();
    assert_eq!(empty_json, "{}");

    let mut fps_ov = ScenePackOverride::default();
    fps_ov.layer_overrides.insert(
        "pinwheel".into(),
        SceneLayerOverride {
            metric: Some(Some("__none__".into())),
            fps_range: Some([1.0, 10.0]),
            ..Default::default()
        },
    );
    // Unbound -> ratio 0 -> lo = 1.0 fps (1000ms/frame); dt=500ms stays on frame 0
    let mut fps_rt = SceneRuntime::default();
    let f0 = fps_rt.render_scene(&loaded_fan, Some(&fps_ov), Some(&make_snap(100.0, 50.0, 50.0)), 500);
    assert_eq!(f0.image.get_pixel(0, 0), [10, 200, 250, 255]);

    // Bind to cpu=100 -> ratio 1 -> hi = 10.0 fps (100ms/frame); dt=120ms advances into frame 1
    fps_ov.layer_overrides.get_mut("pinwheel").unwrap().metric = Some(Some("cpu.usage".into()));
    let mut fps_rt2 = SceneRuntime::default();
    let f1 = fps_rt2.render_scene(&loaded_fan, Some(&fps_ov), Some(&make_snap(100.0, 50.0, 50.0)), 120);
    assert_eq!(f1.image.get_pixel(0, 0), [250, 180, 20, 255]);
}

#[test]
fn independent_tint_layers_and_upgrade_work() {
    let mut def = SceneDef {
        width: 32,
        height: 32,
        layers: vec![
            SceneLayerDef {
                id: "hero".into(),
                name: "Hero".into(),
                kind: SceneLayerKind::Sprite,
                target_layer_id: None,
                animation: None,
                enabled: true,
                x: 0,
                y: 0,
                scale: 1.0,
                z_index: 0,
                opacity: 1.0,
                frames: vec![FrameDef::Simple("h.png".into())],
                metric: Some("cpu.usage".into()),
                playback: LayerPlaybackMode::Loop,
                speed_range: [1.0, 1.0],
            fps_range: None,
                level_range: [0.0, 100.0],
                visible_gte: None,
                visible_lte: None,
                only_when_composite: false,
                tint_metric: Some("temp.cpu".into()),
                tint_palette: TintPalette::Custom,
                tint_range: [40.0, 90.0],
                tint_stops: vec![
                    TintStopDef {
                        value: 40.0,
                        color: "#00ff00".into(),
                        strength: 0.0,
                    },
                    TintStopDef {
                        value: 90.0,
                        color: "#ff0000".into(),
                        strength: 1.0,
                    },
                ],
                stages: vec![],
                opacity_metric: None,
                opacity_metric_range: [0.0, 100.0],
                opacity_output_range: [0.2, 1.0],
            },
            SceneLayerDef {
                id: "glass".into(),
                name: "Glass".into(),
                kind: SceneLayerKind::Sprite,
                target_layer_id: None,
                animation: None,
                enabled: true,
                x: 8,
                y: 0,
                scale: 1.0,
                z_index: 2,
                opacity: 1.0,
                frames: vec![FrameDef::Simple("g.png".into())],
                metric: None,
                playback: LayerPlaybackMode::Loop,
                speed_range: [1.0, 1.0],
            fps_range: None,
                level_range: [0.0, 100.0],
                visible_gte: None,
                visible_lte: None,
                only_when_composite: false,
                tint_metric: None,
                tint_palette: TintPalette::None,
                tint_range: [0.0, 100.0],
                tint_stops: vec![],
                stages: vec![],
                opacity_metric: None,
                opacity_metric_range: [0.0, 100.0],
                opacity_output_range: [0.2, 1.0],
            },
        ],
        composite_rules: vec![],
    };

    // Upgrade embedded tint on `hero` -> extracts `hero_tint` targeting `hero`
    upgrade_embedded_layer_tints(&mut def);
    assert!(validate_scene_def(&def).is_ok());
    assert_eq!(def.layers.len(), 3);
    assert_eq!(def.layers[0].id, "hero");
    assert_eq!(def.layers[0].tint_palette, TintPalette::None);
    assert_eq!(def.layers[1].id, "hero_tint");
    assert_eq!(def.layers[1].kind, SceneLayerKind::Tint);
    assert_eq!(def.layers[1].target_layer_id.as_deref(), Some("hero"));
    assert_eq!(def.layers[1].metric.as_deref(), Some("temp.cpu"));
    assert!(def.layers[1].frames.is_empty());

    let mut layer_frames = HashMap::new();
    layer_frames.insert("hero".into(), vec![(solid_img(4, 4, [100, 120, 140, 255]), 200)]);
    layer_frames.insert("glass".into(), vec![(solid_img(4, 4, [120, 180, 220, 255]), 200)]);
    let loaded = LoadedScene::new(def.clone(), layer_frames.clone());
    let mut rt = SceneRuntime::default();
    // temp_cpu = 90 -> hero becomes pure red, glass stays untouched
    let out = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 50.0, 90.0)), 0);
    let p0 = out.image.get_pixel(0, 0);
    assert!(p0[0] >= 200 && p0[1] <= 10 && p0[2] <= 10 && p0[3] == 255, "unexpected hero red: {p0:?}");
    assert_eq!(out.image.get_pixel(8, 0), [120, 180, 220, 255]);

    // Cross-metric override on `hero_tint` (temp.cpu -> cpu.usage) + global tint targeting __all__
    let mut def_global = def;
    def_global.layers.push(SceneLayerDef {
        id: "global_tint".into(),
        name: "Global Tint".into(),
        kind: SceneLayerKind::Tint,
        target_layer_id: Some("__all__".into()),
        animation: None,
        enabled: true,
        x: 0,
        y: 0,
        scale: 1.0,
        z_index: 1,
        opacity: 1.0,
        frames: vec![],
        metric: Some("mem.usage".into()),
        playback: LayerPlaybackMode::Loop,
        speed_range: [1.0, 1.0],
        fps_range: None,
        level_range: [0.0, 100.0],
        visible_gte: None,
        visible_lte: None,
        only_when_composite: false,
        tint_metric: None,
        tint_palette: TintPalette::Custom,
        tint_range: [0.0, 100.0],
        tint_stops: vec![
            TintStopDef {
                value: 0.0,
                color: "#0000ff".into(),
                strength: 0.0,
            },
            TintStopDef {
                value: 100.0,
                color: "#00ff00".into(),
                strength: 1.0,
            },
        ],
        stages: vec![],
        opacity_metric: None,
        opacity_metric_range: [0.0, 100.0],
        opacity_output_range: [0.2, 1.0],
    });
    assert!(validate_scene_def(&def_global).is_ok());
    let loaded_global = LoadedScene::new(def_global, layer_frames);
    let mut rt2 = SceneRuntime::default();
    // z_index order: hero(0) -> global_tint(1) tints hero to green -> glass(2) drawn later stays [120, 180, 220, 255]
    let out2 = rt2.render_scene(&loaded_global, None, Some(&make_snap(20.0, 100.0, 40.0)), 0);
    let p2 = out2.image.get_pixel(0, 0);
    assert!(p2[1] >= 200 && p2[0] <= 10 && p2[2] <= 10 && p2[3] == 255, "unexpected global green: {p2:?}");
    assert_eq!(out2.image.get_pixel(8, 0), [120, 180, 220, 255]);
}

#[test]
fn unified_linear_pct_range_and_custom_stages_work() {
    let mut def = SceneDef {
        width: 16,
        height: 16,
        layers: vec![
            SceneLayerDef {
                id: "spinner".into(),
                name: "Spinner".into(),
                kind: SceneLayerKind::Sprite,
                target_layer_id: None,
                animation: None,
                enabled: true,
                x: 0,
                y: 0,
                scale: 1.0,
                z_index: 0,
                opacity: 1.0,
                frames: vec![FrameDef::Simple("s0.png".into()), FrameDef::Simple("s1.png".into())],
                metric: Some("cpu.usage".into()),
                playback: LayerPlaybackMode::Speed,
                speed_range: [1.0, 3.0],
                fps_range: Some([1.0, 9.0]),
                level_range: [0.0, 100.0],
                visible_gte: None,
                visible_lte: None,
                only_when_composite: false,
                tint_metric: None,
                tint_palette: TintPalette::None,
                tint_range: [0.0, 100.0],
                tint_stops: vec![],
                stages: vec![],
                opacity_metric: None,
                opacity_metric_range: [0.0, 100.0],
                opacity_output_range: [0.2, 1.0],
            },
            SceneLayerDef {
                id: "staged".into(),
                name: "Staged".into(),
                kind: SceneLayerKind::Sprite,
                target_layer_id: None,
                animation: None,
                enabled: true,
                x: 4,
                y: 0,
                scale: 1.0,
                z_index: 1,
                opacity: 1.0,
                frames: vec![
                    FrameDef::Simple("a0.png".into()),
                    FrameDef::Simple("m0.png".into()),
                    FrameDef::Simple("b0.png".into()),
                    FrameDef::Simple("b1.png".into()),
                ],
                metric: Some("mem.usage".into()),
                playback: LayerPlaybackMode::StageAnim,
                speed_range: [1.0, 1.0],
                fps_range: None,
                level_range: [0.0, 100.0],
                visible_gte: None,
                visible_lte: None,
                only_when_composite: false,
                tint_metric: None,
                tint_palette: TintPalette::None,
                tint_range: [0.0, 100.0],
                tint_stops: vec![],
                stages: vec![
                    LayerStageDef { name: "低".into(), min_value: 0.0, frame_start: 0, frame_count: 1, fps: Some(2.0) },
                    LayerStageDef { name: "中".into(), min_value: 50.0, frame_start: 1, frame_count: 1, fps: Some(4.0) },
                    LayerStageDef { name: "高".into(), min_value: 80.0, frame_start: 2, frame_count: 2, fps: Some(10.0) },
                ],
                opacity_metric: None,
                opacity_metric_range: [0.0, 100.0],
                opacity_output_range: [0.2, 1.0],
            },
            SceneLayerDef {
                id: "meter".into(),
                name: "Meter".into(),
                kind: SceneLayerKind::Sprite,
                target_layer_id: None,
                animation: None,
                enabled: true,
                x: 8,
                y: 0,
                scale: 1.0,
                z_index: 2,
                opacity: 1.0,
                frames: vec![
                    FrameDef::Simple("m0.png".into()),
                    FrameDef::Simple("m1.png".into()),
                    FrameDef::Simple("m2.png".into()),
                ],
                metric: Some("mem.usage".into()),
                playback: LayerPlaybackMode::LevelFrame,
                speed_range: [1.0, 1.0],
                fps_range: None,
                level_range: [0.0, 100.0],
                visible_gte: None,
                visible_lte: None,
                only_when_composite: false,
                tint_metric: None,
                tint_palette: TintPalette::None,
                tint_range: [0.0, 100.0],
                tint_stops: vec![],
                stages: vec![],
                opacity_metric: None,
                opacity_metric_range: [0.0, 100.0],
                opacity_output_range: [0.2, 1.0],
            },
        ],
        composite_rules: vec![],
    };
    def.layers[0].metric = Some("cpu.usage".into());
    let mut layer_frames = HashMap::new();
    layer_frames.insert("spinner".into(), vec![
        (solid_img(2, 2, [10, 10, 10, 255]), 200),
        (solid_img(2, 2, [250, 250, 250, 255]), 200),
    ]);
    layer_frames.insert("staged".into(), vec![
        (solid_img(2, 2, [20, 40, 60, 255]), 200),
        (solid_img(2, 2, [0, 200, 120, 255]), 200),
        (solid_img(2, 2, [100, 200, 100, 255]), 200),
        (solid_img(2, 2, [200, 50, 50, 255]), 200),
    ]);
    layer_frames.insert("meter".into(), vec![
        (solid_img(2, 2, [0, 0, 100, 255]), 200),
        (solid_img(2, 2, [0, 255, 0, 255]), 200),
        (solid_img(2, 2, [255, 0, 0, 255]), 200),
    ]);
    let loaded = LoadedScene::new(def, layer_frames);

    let mut ov = ScenePackOverride::default();
    ov.layer_overrides.insert("spinner".into(), SceneLayerOverride {
        linear_pct_range: Some([20.0, 60.0]),
        ..Default::default()
    });
    ov.layer_overrides.insert("staged".into(), SceneLayerOverride {
        linear_pct_range: Some([20.0, 60.0]),
        ..Default::default()
    });
    ov.layer_overrides.insert("meter".into(), SceneLayerOverride {
        linear_pct_range: Some([20.0, 60.0]),
        ..Default::default()
    });

    let mut rt = SceneRuntime::default();
    // cpu=60 -> lin_ratio=1.0 -> 9.0 fps (~111ms/frame) -> frame 1 [250,250,250]
    // mem=40 -> lin_ratio=0.5 -> staged middle stage [0,200,120], meter frame 1 [0,255,0]
    let out_mid = rt.render_scene(&loaded, Some(&ov), Some(&make_snap(60.0, 40.0, 40.0)), 120);
    assert_eq!(out_mid.image.get_pixel(0, 0), [250, 250, 250, 255]);
    assert_eq!(out_mid.image.get_pixel(4, 0), [0, 200, 120, 255]);
    assert_eq!(out_mid.image.get_pixel(8, 0), [0, 255, 0, 255]);

    // Switch staged to manual custom_stages mapping using Studio's stage fps (10 fps on stage 2)
    ov.layer_overrides.insert("staged".into(), SceneLayerOverride {
        custom_stages: Some(vec![
            SceneStageOverrideDef { min_value: 0.0, stage_index: 0 },
            SceneStageOverrideDef { min_value: 40.0, stage_index: 2 },
        ]),
        ..Default::default()
    });
    let mut rt2 = SceneRuntime::default();
    let out_manual = rt2.render_scene(&loaded, Some(&ov), Some(&make_snap(60.0, 60.0, 40.0)), 120);
    assert_eq!(out_manual.image.get_pixel(4, 0), [200, 50, 50, 255]);
    assert_eq!(out_manual.image.get_pixel(8, 0), [255, 0, 0, 255]);

    // Manual speed_stops & LevelFrame custom_stages support
    let spd_stops = vec![
        SpeedStopDef { value: 0.0, speed_pct: 0.0 },
        SpeedStopDef { value: 50.0, speed_pct: 100.0 },
        SpeedStopDef { value: 100.0, speed_pct: 100.0 },
    ];
    assert!((eval_speed_stops(&spd_stops, 25.0) - 0.5).abs() < 1e-4);
    assert!((eval_speed_stops(&spd_stops, 50.0) - 1.0).abs() < 1e-4);

    ov.layer_overrides.insert("spinner".into(), SceneLayerOverride {
        speed_stops: Some(spd_stops),
        ..Default::default()
    });
    ov.layer_overrides.insert("meter".into(), SceneLayerOverride {
        custom_stages: Some(vec![
            SceneStageOverrideDef { min_value: 0.0, stage_index: 2 },
            SceneStageOverrideDef { min_value: 50.0, stage_index: 0 },
        ]),
        ..Default::default()
    });
    let mut rt3 = SceneRuntime::default();
    // cpu=50 -> speed_stops picks 100% speed (9.0 fps -> 111ms/frame -> frame 1 at 120ms)
    // mem=40 -> meter custom_stages picks frame 2 [255,0,0]
    let out_stops = rt3.render_scene(&loaded, Some(&ov), Some(&make_snap(50.0, 40.0, 40.0)), 120);
    assert_eq!(out_stops.image.get_pixel(0, 0), [250, 250, 250, 255]);
    assert_eq!(out_stops.image.get_pixel(8, 0), [255, 0, 0, 255]);

    // Linear start/end stage endpoints (including subset and reversed endpoints) & inverse pct range
    ov.layer_overrides.insert("staged".into(), SceneLayerOverride {
        linear_pct_range: Some([20.0, 80.0]),
        linear_stage_range: Some([2, 0]),
        ..Default::default()
    });
    ov.layer_overrides.insert("meter".into(), SceneLayerOverride {
        linear_pct_range: Some([80.0, 20.0]),
        linear_stage_range: Some([0, 2]),
        ..Default::default()
    });
    let mut rt4 = SceneRuntime::default();
    // mem=20 -> staged r_lin=0.0 -> stage 2 ([200,50,50]); meter r_lin=1.0 -> frame 2 ([255,0,0])
    let out_bounds = rt4.render_scene(&loaded, Some(&ov), Some(&make_snap(50.0, 20.0, 40.0)), 120);
    assert_eq!(out_bounds.image.get_pixel(4, 0), [200, 50, 50, 255]);
    assert_eq!(out_bounds.image.get_pixel(8, 0), [255, 0, 0, 255]);
}

#[test]
fn scene_tint_step_mode_uses_hard_thresholds() {
    let img = solid_img(2, 2, [52, 224, 214, 255]);
    let stops = vec![
        TintStopDef { value: 0.0, color: "#36d7cf".into(), strength: 0.0 },
        TintStopDef { value: 10.0, color: "#ffbe26".into(), strength: 0.55 },
        TintStopDef { value: 100.0, color: "#ff4430".into(), strength: 0.85 },
    ];
    let at10 = apply_custom_tint_stops_with_mode(&img, &stops, 10.0, TintCurveMode::Step);
    let at34 = apply_custom_tint_stops_with_mode(&img, &stops, 34.0, TintCurveMode::Step);
    let at99 = apply_custom_tint_stops_with_mode(&img, &stops, 99.0, TintCurveMode::Step);
    assert_eq!(at34.get_pixel(0, 0), at10.get_pixel(0, 0));
    assert_eq!(at99.get_pixel(0, 0), at10.get_pixel(0, 0));
    let p = at34.get_pixel(0, 0);
    assert!(p[0] > p[1] && p[1] > p[2], "expected yellow at 34% in step mode, got {p:?}");
}
fn unavailable_scene(playback: &str) -> LoadedScene {
    let def: SceneDef = serde_json::from_str(&format!(
        r#"{{"width":32,"height":32,"layers":[{{"id":"fan","name":"fan","frames":[],
        "metric":"fan.cpu","fallback":"mem.usage","playback":"{playback}",
        "speed_range":[1.0,1.0],"level_range":[0,4000]}}]}}"#
    ))
    .expect("scene with legacy fallback field still parses");
    let mut frames = HashMap::new();
    frames.insert(
        "fan".to_string(),
        vec![
            (solid_img(4, 4, [10, 200, 250, 255]), 200),
            (solid_img(4, 4, [250, 180, 20, 255]), 200),
        ],
    );
    LoadedScene::new(def, frames)
}

#[test]
fn unavailable_metric_hides_layer_by_default_and_ignores_legacy_fallback() {
    let loaded = unavailable_scene("loop");
    let mut rt = SceneRuntime::default();
    // fan.cpu unavailable; mem.usage (the legacy fallback) is available but must not be used.
    let out = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 50.0, 50.0)), 250);
    assert_eq!(out.image.get_pixel(0, 0)[3], 0);
}

#[test]
fn unavailable_metric_static_freezes_animation_on_first_frame() {
    let loaded = unavailable_scene("loop");
    let mut rt = SceneRuntime::default();
    rt.set_policy(UnavailablePolicy::Static);
    let snap = make_snap(20.0, 50.0, 50.0);
    let a = rt.render_scene(&loaded, None, Some(&snap), 0);
    let b = rt.render_scene(&loaded, None, Some(&snap), 250);
    assert_eq!(a.image.get_pixel(0, 0), [10, 200, 250, 255]);
    assert_eq!(b.image.get_pixel(0, 0), [10, 200, 250, 255]);
}

#[test]
fn unavailable_metric_static_does_not_draw_level_gauge_layers() {
    let loaded = unavailable_scene("level_frame");
    let mut rt = SceneRuntime::default();
    rt.set_policy(UnavailablePolicy::Static);
    let out = rt.render_scene(&loaded, None, Some(&make_snap(20.0, 50.0, 50.0)), 0);
    assert_eq!(out.image.get_pixel(0, 0)[3], 0);
}

// ---- tray layers share clocks with desktop layers ---------------------------------------

fn anim_scene() -> LoadedScene {
    let def: SceneDef = serde_json::from_str(
        r#"{"width":32,"height":32,"layers":[
          {"id":"hero","name":"hero","animation":"spin","frames":[],"metric":"cpu.usage",
           "playback":"speed","fps_range":[2.8,10.0]},
          {"id":"hero_mem","name":"hero mem","animation":"spin","frames":[],"metric":"mem.usage",
           "playback":"speed","fps_range":[2.8,10.0]}
        ]}"#,
    )
    .unwrap();
    let mut frames = HashMap::new();
    let mk = |n: u8| (solid_img(4, 4, [n * 10, 100, 200, 255]), 160u32);
    frames.insert("hero".to_string(), (0..12).map(mk).collect::<Vec<_>>());
    frames.insert("hero_mem".to_string(), (0..12).map(mk).collect::<Vec<_>>());
    LoadedScene::new(def, frames)
}

fn tray_with(metrics: &[(&str, &str)]) -> crate::tray_scene::LoadedTray {
    use crate::tray_scene::{ComposerLayerInput, LoadedTray, TrayComposer, TrayLayerDef};
    let anim: AnimationDef = serde_json::from_str(
        r#"{"name":"spin","playback":"speed","fps_range":[2.8,10.0],"frames":["f.png"]}"#,
    )
    .unwrap();
    let img = solid_img(4, 4, [9, 9, 9, 255]);
    let mut layers = Vec::new();
    let mut frames = HashMap::new();
    for (i, (id, metric)) in metrics.iter().enumerate() {
        let def = TrayLayerDef {
            id: id.to_string(),
            name: String::new(),
            animation: "spin".into(),
            metric: Some(metric.to_string()),
            x: 0,
            y: 0,
            scale: 1.0,
            z_index: i as i32,
            opacity: 1.0,
            enabled: true,
            visible_gte: None,
            visible_lte: None,
        };
        let mut layer = def.to_layer(&anim);
        layer.frames = vec![];
        frames.insert(layer.id.clone(), (0..12).map(|n| (solid_img(4, 4, [n * 10, 1, 1, 255]), 160u32)).collect());
        layers.push(layer);
    }
    let inputs: Vec<ComposerLayerInput> = (0..layers.len())
        .map(|_| ComposerLayerInput { anim_key: "spin", x: 0, y: 0, scale: 1.0, opacity: 1.0, frames: vec![vec![&img]] })
        .collect();
    let composer = TrayComposer::build(&inputs, 16, &mut crate::frame_sizes::SizedFrameCache::default());
    LoadedTray { layers, frames, composer }
}

#[test]
fn tray_and_desktop_layers_with_same_animation_and_metric_show_the_same_frame() {
    let scene = anim_scene();
    let tray = tray_with(&[("star", "cpu.usage"), ("other", "mem.usage")]);
    for (cpu, mem, step) in [(0.0, 90.0, 100.0), (60.0, 10.0, 100.0), (100.0, 30.0, 37.0), (80.0, 80.0, 250.0)] {
        let snap = make_snap(cpu, mem, 50.0);
        let mut rt = SceneRuntime::default();
        for n in 0..100 {
            rt.advance_clock(step);
            // Alternate evaluation order: the result must not depend on who goes first.
            let (picks, pet) = if n % 2 == 0 {
                let t = rt.tray_layer_frames(&tray, None, Some(&snap));
                (t, rt.render_scene(&scene, None, Some(&snap), 0))
            } else {
                let p = rt.render_scene(&scene, None, Some(&snap), 0);
                (rt.tray_layer_frames(&tray, None, Some(&snap)), p)
            };
            assert_eq!(picks[0], pet.layer_frame_indices.get("hero").copied(), "cpu layer, step {n}");
            assert_eq!(picks[1], pet.layer_frame_indices.get("hero_mem").copied(), "mem layer, step {n}");
        }
    }
}

#[test]
fn different_metric_gives_an_independent_clock() {
    let tray = tray_with(&[("a", "cpu.usage"), ("b", "mem.usage")]);
    let snap = make_snap(100.0, 0.0, 50.0);
    let mut rt = SceneRuntime::default();
    let mut diverged = false;
    for _ in 0..30 {
        rt.advance_clock(100.0);
        let p = rt.tray_layer_frames(&tray, None, Some(&snap));
        diverged |= p[0] != p[1];
    }
    assert!(diverged, "10 fps vs 2.8 fps layers must drift apart");
}

#[test]
fn tray_clock_runs_without_the_desktop_sprite() {
    let scene = anim_scene();
    let tray = tray_with(&[("star", "cpu.usage")]);
    let snap = make_snap(100.0, 0.0, 50.0);
    let mut tray_only = SceneRuntime::default();
    let mut full = SceneRuntime::default();
    for _ in 0..40 {
        tray_only.advance_clock(100.0);
        let t = tray_only.tray_layer_frames(&tray, None, Some(&snap));
        let f = full.render_scene(&scene, None, Some(&snap), 100);
        assert_eq!(t[0], f.layer_frame_indices.get("hero").copied());
    }
    // 4 s at 10 fps over 12 frames.
    assert_eq!(tray_only.tray_layer_frames(&tray, None, Some(&snap))[0], Some(40 % 12));
}

#[test]
fn tray_layer_follows_unavailable_policy_enabled_flag_and_first_snapshot() {
    let tray = tray_with(&[("star", "cpu.usage")]);
    let mut rt = SceneRuntime::default();
    assert_eq!(rt.tray_layer_frames(&tray, None, None), vec![Some(0)]);

    let mut snap = make_snap(50.0, 40.0, 50.0);
    snap.metrics.get_mut("cpu.usage").unwrap().available = false;
    rt.advance_clock(300.0);
    assert_eq!(rt.tray_layer_frames(&tray, None, Some(&snap)), vec![None]);
    rt.set_policy(UnavailablePolicy::Static);
    rt.advance_clock(300.0);
    assert_eq!(rt.tray_layer_frames(&tray, None, Some(&snap)), vec![Some(0)]);

    let mut ov = ScenePackOverride::default();
    ov.layer_overrides.insert("tray:star".into(), SceneLayerOverride { enabled: Some(false), ..Default::default() });
    let ok = make_snap(50.0, 40.0, 50.0);
    assert_eq!(rt.tray_layer_frames(&tray, Some(&ov), Some(&ok)), vec![None]);
}

#[test]
fn tray_layer_metric_override_rebinds_the_layer() {
    let tray = tray_with(&[("star", "cpu.usage")]);
    let snap = make_snap(100.0, 0.0, 50.0);
    let mut ov = ScenePackOverride::default();
    ov.layer_overrides.insert(
        "tray:star".into(),
        SceneLayerOverride { metric: Some(Some("mem.usage".into())), ..Default::default() },
    );
    let (mut a, mut b) = (SceneRuntime::default(), SceneRuntime::default());
    a.advance_clock(1000.0);
    b.advance_clock(1000.0);
    let fast = a.tray_layer_frames(&tray, None, Some(&snap))[0];
    let slow = b.tray_layer_frames(&tray, Some(&ov), Some(&snap))[0];
    assert_ne!(fast, slow, "cpu 100% (10 fps) vs mem 0% (2.8 fps) after 1 s");
}
