import {
  applyMoodTint,
  createRgba,
  getLv0StarterTemplates,
  scaleNearest,
  setPixel
} from "./builtinProps.ts";
import {
  bakePixelSafeTrayStates,
  cropToUnionBox,
  normalizeToTraySize,
  preprocessSingleImage
} from "./singleImageRevival.ts";
import {
  buildStarAquaSceneTemplate,
  makeColorfulPinwheelFrames,
  makeSpinningStarHeroFrames,
  makeTankWaterPreviewFrames
} from "./starAquaScene.ts";
import type { BakedTrayStates, FrameDef, RgbaBuffer } from "./types.ts";

export type LayerPlaybackMode = "loop" | "speed" | "level_frame" | "stage_anim";
export type TintPalette = "none" | "thermal" | "cool_blue" | "neon_purple" | "alert_red" | "eco_green" | "custom";
export type ConditionOp = "gte" | "lte";
export type CompositeMatchMode = "all" | "any";

export interface TintStopDef {
  value: number;
  color: string;
  strength: number;
}

export interface LayerStageDef {
  name: string;
  min_value: number;
  frame_start: number;
  frame_count: number;
  fps?: number | null;
}

export type SceneLayerKind = "sprite" | "tint";

export interface SceneLayerDef {
  id: string;
  name: string;
  kind?: SceneLayerKind;
  target_layer_id?: string | null;
  enabled: boolean;
  x: number;
  y: number;
  scale: number;
  z_index: number;
  opacity: number;
  frames: FrameDef[];
  metric: string | null;
  fallback: string | null;
  playback: LayerPlaybackMode;
  speed_range: [number, number];
  fps_range?: [number, number] | null;
  level_range: [number, number];
  visible_gte: number | null;
  visible_lte: number | null;
  only_when_composite: boolean;
  tint_metric: string | null;
  tint_palette: TintPalette;
  tint_range: [number, number];
  tint_stops?: TintStopDef[];
  stages: LayerStageDef[];
  opacity_metric: string | null;
  opacity_metric_range: [number, number];
  opacity_output_range: [number, number];
}

export interface CompositeCondition {
  metric: string;
  op: ConditionOp;
  value: number;
}

export interface CompositeRuleDef {
  id: string;
  name: string;
  enabled: boolean;
  match_mode: CompositeMatchMode;
  conditions: CompositeCondition[];
  show_layers: string[];
  hide_layers: string[];
  override_tint: TintPalette | null;
  trigger_alert_halo: boolean;
}

export interface SceneDef {
  width: number;
  height: number;
  layers: SceneLayerDef[];
  composite_rules: CompositeRuleDef[];
}

export interface BuiltinSceneAsset {
  id: string;
  name: string;
  category: "character" | "effect" | "prop";
  frames: { rgba: RgbaBuffer; ms: number }[];
}

export interface SceneTemplate {
  id: string;
  name: string;
  desc: string;
  def: SceneDef;
  layerFrames: Map<string, { rgba: RgbaBuffer; ms: number }[]>;
}

const OUTLINE: [number, number, number, number] = [18, 22, 34, 255];

function makeCatFrame(legShift: number): RgbaBuffer {
  const base16 = getLv0StarterTemplates().find((t) => t.id === "cat_sprite")!.base16;
  const img32 = scaleNearest(base16, 32);
  if (legShift === 0) return img32;
  const shifted = createRgba(32, 32);
  for (let y = 0; y < 32; y++) {
    const sy = y + 2;
    if (sy < 32) {
      for (let x = 0; x < 32; x++) {
        const idx = (sy * 32 + x) * 4;
        setPixel(shifted, x, y, [
          img32.data[idx],
          img32.data[idx + 1],
          img32.data[idx + 2],
          img32.data[idx + 3]
        ]);
      }
    }
  }
  return shifted;
}

function makeDropFrame(squash: number): RgbaBuffer {
  const base16 = getLv0StarterTemplates().find((t) => t.id === "water_drop")!.base16;
  const img32 = scaleNearest(base16, 32);
  if (squash === 0) return img32;
  const out = createRgba(32, 32);
  for (let y = 2; y < 32; y++) {
    for (let x = 0; x < 32; x++) {
      const idx = (y * 32 + x) * 4;
      setPixel(out, x, y - 2, [
        img32.data[idx],
        img32.data[idx + 1],
        img32.data[idx + 2],
        img32.data[idx + 3]
      ]);
    }
  }
  return out;
}

function makeOrbFrame(pulse: number): RgbaBuffer {
  const base16 = getLv0StarterTemplates().find((t) => t.id === "cyber_orb")!.base16;
  const out = scaleNearest(base16, 32);
  if (pulse === 1) {
    for (let y = 11; y <= 21; y++) {
      for (let x = 11; x <= 21; x++) {
        const d = (x - 16) * (x - 16) + (y - 16) * (y - 16);
        if (d <= 16) setPixel(out, x, y, [186, 255, 252, 255]);
      }
    }
  }
  return out;
}

function drawDropAt(img: RgbaBuffer, ox: number, oy: number): void {
  const blue: [number, number, number, number] = [96, 198, 255, 255];
  const hi: [number, number, number, number] = [225, 250, 255, 255];
  const pts: [number, number, [number, number, number, number]][] = [
    [1, 0, OUTLINE],
    [1, 1, OUTLINE], [2, 1, OUTLINE],
    [0, 2, OUTLINE], [1, 2, hi], [2, 2, OUTLINE],
    [0, 3, OUTLINE], [1, 3, blue], [2, 3, blue], [3, 3, OUTLINE],
    [0, 4, OUTLINE], [1, 4, blue], [2, 4, blue], [3, 4, OUTLINE],
    [1, 5, OUTLINE], [2, 5, OUTLINE]
  ];
  for (const [dx, dy, c] of pts) setPixel(img, ox + dx, oy + dy, c);
}

function makeSweatFrame(dropCount: 1 | 2 | 3): RgbaBuffer {
  const img = createRgba(16, 16);
  drawDropAt(img, 1, 2);
  if (dropCount >= 2) drawDropAt(img, 7, 1);
  if (dropCount >= 3) drawDropAt(img, 11, 5);
  return img;
}

function makeSteamFrame(phase: 0 | 1): RgbaBuffer {
  const img = createRgba(16, 16);
  const w: [number, number, number, number] = [248, 252, 255, 235];
  const g: [number, number, number, number] = [196, 214, 238, 210];
  const off = phase === 1 ? -1 : 0;
  const cols = [4, 10];
  for (const cx of cols) {
    setPixel(img, cx, 12 + off, g);
    setPixel(img, cx + 1, 10 + off, w);
    setPixel(img, cx, 8 + off, w);
    setPixel(img, cx - 1, 6 + off, w);
    setPixel(img, cx, 4 + off, g);
  }
  return img;
}

function makeFireFrame(phase: 0 | 1): RgbaBuffer {
  const img = createRgba(24, 24);
  const red: [number, number, number, number] = [255, 68, 42, 230];
  const orange: [number, number, number, number] = [255, 164, 38, 235];
  const yellow: [number, number, number, number] = [255, 236, 98, 240];
  for (let x = 3; x <= 20; x++) {
    const h = 4 + ((x * 3 + phase * 5) % 6);
    for (let dy = 0; dy < h; dy++) {
      const y = 22 - dy;
      const col = dy < 2 ? yellow : dy < 4 ? orange : red;
      setPixel(img, x, y, col);
    }
  }
  return img;
}

function makeZzzFrame(step: 0 | 1 | 2): RgbaBuffer {
  const img = createRgba(16, 16);
  const col: [number, number, number, number] = [176, 224, 255, 245];
  const drawZ = (ox: number, oy: number) => {
    for (let dx = 0; dx < 4; dx++) {
      setPixel(img, ox + dx, oy, col);
      setPixel(img, ox + dx, oy + 3, col);
    }
    setPixel(img, ox + 2, oy + 1, col);
    setPixel(img, ox + 1, oy + 2, col);
  };
  drawZ(2, 10);
  if (step >= 1) drawZ(6, 6);
  if (step >= 2) drawZ(10, 2);
  return img;
}

function makeAlertBangFrame(bright: boolean): RgbaBuffer {
  const img = createRgba(16, 16);
  const fill: [number, number, number, number] = bright ? [255, 92, 82, 255] : [220, 48, 42, 235];
  for (let y = 2; y <= 10; y++) {
    setPixel(img, 7, y, fill);
    setPixel(img, 8, y, fill);
  }
  setPixel(img, 7, 12, fill);
  setPixel(img, 8, 12, fill);
  return img;
}

function makePropAnimFrames(propId: string, ms: number): { rgba: RgbaBuffer; ms: number }[] {
  // Reuse Studio builtin prop drawer via quick baked helper (safezone x:4..15, y:3..15)
  const frames: { rgba: RgbaBuffer; ms: number }[] = [];
  const tempBase = createRgba(16, 16);
  const baked = bakePixelSafeTrayStates(tempBase);
  void baked;
  // Simple clean prop sprites at 16x16
  const cyan: [number, number, number, number] = [56, 218, 226, 255];
  const amber: [number, number, number, number] = [255, 198, 48, 255];
  const red: [number, number, number, number] = [255, 68, 68, 255];
  const green: [number, number, number, number] = [44, 214, 118, 255];
  const white: [number, number, number, number] = [245, 250, 255, 255];

  if (propId === "windmill") {
    for (let f = 0; f < 2; f++) {
      const img = createRgba(16, 16);
      const blade = f === 0 ? cyan : amber;
      for (let i = 4; i <= 11; i++) {
        setPixel(img, f === 0 ? 7 : i, f === 0 ? i : 7, blade);
        setPixel(img, f === 0 ? 8 : i, f === 0 ? i : 8, white);
      }
      setPixel(img, 7, 7, OUTLINE);
      setPixel(img, 8, 8, OUTLINE);
      frames.push({ rgba: img, ms });
    }
  } else if (propId === "mem_bar") {
    for (let lvl = 1; lvl <= 3; lvl++) {
      const img = createRgba(16, 16);
      for (let y = 3; y <= 13; y++) {
        for (let x = 5; x <= 10; x++) {
          const edge = x === 5 || x === 10 || y === 3 || y === 13;
          if (edge) {
            setPixel(img, x, y, OUTLINE);
          } else if (y >= 13 - lvl * 3) {
            setPixel(img, x, y, lvl === 3 ? red : lvl === 2 ? amber : green);
          } else {
            setPixel(img, x, y, [38, 46, 62, 255]);
          }
        }
      }
      frames.push({ rgba: img, ms });
    }
  } else {
    // Thermometer default 3 levels
    for (let lvl = 1; lvl <= 3; lvl++) {
      const img = createRgba(16, 16);
      for (let y = 2; y <= 12; y++) {
        setPixel(img, 6, y, OUTLINE);
        setPixel(img, 9, y, OUTLINE);
        const filled = y >= 11 - lvl * 3;
        setPixel(img, 7, y, filled ? red : white);
        setPixel(img, 8, y, filled ? red : white);
      }
      for (let y = 12; y <= 14; y++) {
        for (let x = 5; x <= 10; x++) {
          setPixel(img, x, y, x === 5 || x === 10 || y === 14 ? OUTLINE : red);
        }
      }
      frames.push({ rgba: img, ms });
    }
  }
  return frames;
}

export function getBuiltinSceneAssets(): BuiltinSceneAsset[] {
  return [
    {
      id: "hero_star_spin",
      name: "旋转星核小灵 (12帧自转)",
      category: "character",
      frames: makeSpinningStarHeroFrames()
    },
    {
      id: "hero_drop",
      name: "水滴小灵",
      category: "character",
      frames: [
        { rgba: makeDropFrame(0), ms: 420 },
        { rgba: makeDropFrame(1), ms: 260 }
      ]
    },
    {
      id: "hero_cat",
      name: "青紫猫耳",
      category: "character",
      frames: [
        { rgba: makeCatFrame(0), ms: 420 },
        { rgba: makeCatFrame(1), ms: 260 }
      ]
    },
    {
      id: "hero_orb",
      name: "赛博能量球",
      category: "character",
      frames: [
        { rgba: makeOrbFrame(0), ms: 450 },
        { rgba: makeOrbFrame(1), ms: 320 }
      ]
    },
    {
      id: "fx_sweat",
      name: "汗滴 (3档渐多)",
      category: "effect",
      frames: [
        { rgba: makeSweatFrame(1), ms: 350 },
        { rgba: makeSweatFrame(2), ms: 350 },
        { rgba: makeSweatFrame(3), ms: 350 }
      ]
    },
    {
      id: "fx_steam",
      name: "头顶蒸汽",
      category: "effect",
      frames: [
        { rgba: makeSteamFrame(0), ms: 280 },
        { rgba: makeSteamFrame(1), ms: 280 }
      ]
    },
    {
      id: "fx_fire",
      name: "着火光环",
      category: "effect",
      frames: [
        { rgba: makeFireFrame(0), ms: 200 },
        { rgba: makeFireFrame(1), ms: 200 }
      ]
    },
    {
      id: "fx_zzz",
      name: "打盹 Zzz",
      category: "effect",
      frames: [
        { rgba: makeZzzFrame(0), ms: 450 },
        { rgba: makeZzzFrame(1), ms: 450 },
        { rgba: makeZzzFrame(2), ms: 450 }
      ]
    },
    {
      id: "fx_alert",
      name: "告警感叹号",
      category: "effect",
      frames: [
        { rgba: makeAlertBangFrame(true), ms: 300 },
        { rgba: makeAlertBangFrame(false), ms: 300 }
      ]
    },
    {
      id: "prop_pinwheel_hd",
      name: "四叶彩色风车 (8帧)",
      category: "prop",
      frames: makeColorfulPinwheelFrames()
    },
    {
      id: "fx_waterline_50",
      name: "波浪水位线 (50%)",
      category: "effect",
      frames: makeTankWaterPreviewFrames()
    },
    {
      id: "prop_mem",
      name: "内存条 (3档)",
      category: "prop",
      frames: makePropAnimFrames("mem_bar", 400)
    },
    {
      id: "prop_windmill",
      name: "旋转风车",
      category: "prop",
      frames: makePropAnimFrames("windmill", 260)
    },
    {
      id: "prop_temp",
      name: "温度计 (3档)",
      category: "prop",
      frames: makePropAnimFrames("thermometer", 400)
    }
  ];
}

function assetFrames(assetId: string): { rgba: RgbaBuffer; ms: number }[] {
  const found = getBuiltinSceneAssets().find((a) => a.id === assetId);
  return found ? found.frames : [];
}

export function resolveLayerFpsRange(
  layer: SceneLayerDef,
  frames?: { ms: number }[]
): [number, number] {
  if (Array.isArray(layer.fps_range) && layer.fps_range.length === 2) {
    const lo = Math.max(0.5, Math.min(10, Number(layer.fps_range[0]) || 0.5));
    const hi = Math.max(lo, Math.min(10, Number(layer.fps_range[1]) || lo));
    return [Math.round(lo * 10) / 10, Math.round(hi * 10) / 10];
  }
  const fList = frames && frames.length ? frames : layer.frames;
  const avgMs =
    fList && fList.length
      ? fList.reduce((acc, f) => acc + Math.max(80, typeof f === "string" ? 250 : Number(f.ms) || 250), 0) /
        fList.length
      : 250;
  const baseFps = 1000 / Math.max(80, avgMs);
  const lo = Math.max(0.5, Math.min(10, Math.round(baseFps * (layer.speed_range?.[0] ?? 0.6) * 10) / 10));
  const hi = Math.max(lo, Math.min(10, Math.round(baseFps * (layer.speed_range?.[1] ?? 3.0) * 10) / 10));
  return [lo, hi];
}

function makeLayerDef(partial: Partial<SceneLayerDef> & { id: string; name: string }, frames: { rgba: RgbaBuffer; ms: number }[]): SceneLayerDef {
  return {
    id: partial.id,
    name: partial.name,
    kind: partial.kind ?? "sprite",
    target_layer_id: partial.target_layer_id ?? null,
    enabled: partial.enabled ?? true,
    x: partial.x ?? 0,
    y: partial.y ?? 0,
    scale: partial.scale ?? 1,
    z_index: partial.z_index ?? 0,
    opacity: partial.opacity ?? 1,
    frames:
      (partial.kind ?? "sprite") === "tint"
        ? []
        : frames.map((f, idx) => ({ file: `frame_${String(idx + 1).padStart(2, "0")}.png`, ms: f.ms })),
    metric: partial.metric ?? null,
    fallback: partial.fallback ?? null,
    playback: partial.playback ?? "loop",
    speed_range: partial.speed_range ?? [0.6, 3.0],
    fps_range: partial.fps_range ?? null,
    level_range: partial.level_range ?? [0, 100],
    visible_gte: partial.visible_gte ?? null,
    visible_lte: partial.visible_lte ?? null,
    only_when_composite: partial.only_when_composite ?? false,
    tint_metric: partial.tint_metric ?? null,
    tint_palette: partial.tint_palette ?? "none",
    tint_range: partial.tint_range ?? [45, 85],
    tint_stops: partial.tint_stops ?? [],
    stages: partial.stages ?? [],
    opacity_metric: partial.opacity_metric ?? null,
    opacity_metric_range: partial.opacity_metric_range ?? [0, 100],
    opacity_output_range: partial.opacity_output_range ?? [0.2, 1.0]
  };
}

export function makeTintLayerDef(
  partial: Partial<SceneLayerDef> & { id: string; name: string }
): SceneLayerDef {
  return makeLayerDef(
    {
      playback: "loop",
      tint_palette: "custom",
      tint_range: [0, 100],
      ...partial,
      kind: "tint",
      target_layer_id: partial.target_layer_id ?? "__all__"
    },
    []
  );
}

/**
 * Upgrade legacy sprite layers with embedded `tint_palette !== "none"` into
 * separate companion `kind: "tint"` layers targeting those sprite layers.
 */
export function upgradeLegacyEmbeddedTints(layers: SceneLayerDef[]): SceneLayerDef[] {
  const existingIds = new Set(layers.map((l) => l.id));
  const out: SceneLayerDef[] = [];
  for (const raw of layers) {
    const kind: SceneLayerKind = raw.kind === "tint" ? "tint" : "sprite";
    const layer: SceneLayerDef = {
      ...raw,
      kind,
      target_layer_id: raw.target_layer_id ?? null
    };
    if (kind === "sprite" && layer.tint_palette !== "none") {
      const base = `${layer.id}_tint`;
      let tintId = base;
      let idx = 2;
      while (existingIds.has(tintId)) {
        tintId = `${base}_${idx++}`;
      }
      existingIds.add(tintId);
      const tintName = layer.name.includes("染色") ? layer.name : `${layer.name} · 本体染色`;
      const tintLayer = makeTintLayerDef({
        id: tintId,
        name: tintName,
        target_layer_id: layer.id,
        enabled: layer.enabled,
        z_index: layer.z_index,
        metric: layer.tint_metric ?? layer.metric ?? null,
        fallback: layer.fallback ?? null,
        visible_gte: layer.visible_gte,
        visible_lte: layer.visible_lte,
        only_when_composite: layer.only_when_composite,
        tint_palette: layer.tint_palette,
        tint_range: [...layer.tint_range] as [number, number],
        tint_stops: (layer.tint_stops ?? []).map((s) => ({ ...s }))
      });
      layer.tint_palette = "none";
      layer.tint_metric = null;
      layer.tint_stops = [];
      out.push(layer, tintLayer);
    } else {
      out.push(layer);
    }
  }
  return out;
}

export function getStarterSceneTemplates(): SceneTemplate[] {
  // 1. Natural expression (Hero speed=CPU + color=Temp + Sweat=Mem + Steam>=75 + Fire composite + Zzz idle composite)
  const t1Frames = new Map<string, { rgba: RgbaBuffer; ms: number }[]>();
  t1Frames.set("fire", assetFrames("fx_fire"));
  t1Frames.set("hero", assetFrames("hero_drop"));
  t1Frames.set("sweat", assetFrames("fx_sweat"));
  t1Frames.set("steam", assetFrames("fx_steam"));
  t1Frames.set("zzz", assetFrames("fx_zzz"));

  const t1: SceneTemplate = {
    id: "natural_expression",
    name: "自然表情流（动作+变色+出汗）",
    desc: "不靠道具：奔跑看 CPU、身体变色看温度、额头汗量看内存，高热过载自动冒蒸汽/着火，低载打盹",
    def: {
      width: 64,
      height: 64,
      layers: [
        makeLayerDef(
          {
            id: "fire",
            name: "着火大特效",
            x: 8,
            y: 12,
            scale: 2,
            z_index: 0,
            only_when_composite: true,
            playback: "loop"
          },
          t1Frames.get("fire")!
        ),
        makeLayerDef(
          {
            id: "hero",
            name: "小灵主角",
            x: 8,
            y: 12,
            scale: 1.5,
            z_index: 1,
            metric: "cpu.usage",
            fallback: "mem.usage",
            playback: "speed",
            speed_range: [0.6, 3.4],
            fps_range: [2.0, 9.0]
          },
          t1Frames.get("hero")!
        ),
        makeTintLayerDef({
          id: "hero_tint",
          name: "小灵主角 · 本体染色",
          target_layer_id: "hero",
          z_index: 1,
          metric: "temp.cpu",
          tint_palette: "thermal",
          tint_range: [45, 85]
        }),
        makeLayerDef(
          {
            id: "sweat",
            name: "额头出汗",
            x: 40,
            y: 16,
            scale: 1,
            z_index: 2,
            metric: "mem.usage",
            playback: "level_frame",
            level_range: [50, 95],
            visible_gte: 50
          },
          t1Frames.get("sweat")!
        ),
        makeLayerDef(
          {
            id: "steam",
            name: "头顶蒸汽",
            x: 24,
            y: 2,
            scale: 1,
            z_index: 3,
            metric: "temp.cpu",
            playback: "speed",
            speed_range: [1.0, 2.5],
            visible_gte: 72
          },
          t1Frames.get("steam")!
        ),
        makeLayerDef(
          {
            id: "zzz",
            name: "打盹 Zzz",
            x: 42,
            y: 4,
            scale: 1,
            z_index: 4,
            only_when_composite: true,
            playback: "loop"
          },
          t1Frames.get("zzz")!
        )
      ],
      composite_rules: [
        {
          id: "comp_burn",
          name: "满载着火",
          enabled: true,
          match_mode: "all",
          conditions: [
            { metric: "cpu.usage", op: "gte", value: 80 },
            { metric: "temp.cpu", op: "gte", value: 78 }
          ],
          show_layers: ["fire"],
          hide_layers: ["zzz"],
          override_tint: "alert_red",
          trigger_alert_halo: true
        },
        {
          id: "comp_nap",
          name: "低载打盹",
          enabled: true,
          match_mode: "all",
          conditions: [
            { metric: "cpu.usage", op: "lte", value: 18 },
            { metric: "gpu.usage", op: "lte", value: 20 }
          ],
          show_layers: ["zzz"],
          hide_layers: [],
          override_tint: null,
          trigger_alert_halo: false
        }
      ]
    },
    layerFrames: t1Frames
  };

  // 2. Three independent sprites side-by-side (160x64)
  const t2Frames = new Map<string, { rgba: RgbaBuffer; ms: number }[]>();
  t2Frames.set("sprite_cpu", assetFrames("hero_cat"));
  t2Frames.set("sprite_mem", assetFrames("hero_drop"));
  t2Frames.set("mem_sweat", assetFrames("fx_sweat"));
  t2Frames.set("sprite_gpu", assetFrames("hero_orb"));
  t2Frames.set("gpu_fire", assetFrames("fx_fire"));

  const t2: SceneTemplate = {
    id: "three_sprites",
    name: "三小灵排排坐（无主角多Sprite）",
    desc: "左猫看 CPU、中水滴看内存并冒汗、右能量球看 GPU，互不干扰同时反映三路状态",
    def: {
      width: 160,
      height: 64,
      layers: [
        makeLayerDef(
          {
            id: "sprite_cpu",
            name: "左·猫耳(CPU)",
            x: 8,
            y: 12,
            scale: 1.5,
            z_index: 1,
            metric: "cpu.usage",
            playback: "speed",
            speed_range: [0.5, 3.2],
            fps_range: [1.8, 9.0]
          },
          t2Frames.get("sprite_cpu")!
        ),
        makeTintLayerDef({
          id: "sprite_cpu_tint",
          name: "左·猫耳 · 本体染色",
          target_layer_id: "sprite_cpu",
          z_index: 1,
          metric: "temp.cpu",
          tint_palette: "thermal",
          tint_range: [50, 85]
        }),
        makeLayerDef(
          {
            id: "sprite_mem",
            name: "中·水滴(内存)",
            x: 56,
            y: 12,
            scale: 1.5,
            z_index: 1,
            metric: "mem.usage",
            playback: "speed",
            speed_range: [0.5, 2.8],
            fps_range: [1.8, 8.5]
          },
          t2Frames.get("sprite_mem")!
        ),
        makeTintLayerDef({
          id: "sprite_mem_tint",
          name: "中·水滴 · 本体染色",
          target_layer_id: "sprite_mem",
          z_index: 1,
          metric: "mem.usage",
          tint_palette: "eco_green",
          tint_range: [40, 95]
        }),
        makeLayerDef(
          {
            id: "mem_sweat",
            name: "中·内存汗滴",
            x: 86,
            y: 14,
            scale: 1,
            z_index: 2,
            metric: "mem.usage",
            playback: "level_frame",
            level_range: [55, 95],
            visible_gte: 55
          },
          t2Frames.get("mem_sweat")!
        ),
        makeLayerDef(
          {
            id: "gpu_fire",
            name: "右·高载火焰",
            x: 108,
            y: 12,
            scale: 1.8,
            z_index: 0,
            metric: "gpu.usage",
            fallback: "net.speed",
            playback: "loop",
            visible_gte: 75
          },
          t2Frames.get("gpu_fire")!
        ),
        makeLayerDef(
          {
            id: "sprite_gpu",
            name: "右·能量球(GPU)",
            x: 106,
            y: 12,
            scale: 1.5,
            z_index: 1,
            metric: "gpu.usage",
            fallback: "net.speed",
            playback: "speed",
            speed_range: [0.6, 3.5],
            fps_range: [2.0, 9.5]
          },
          t2Frames.get("sprite_gpu")!
        ),
        makeTintLayerDef({
          id: "sprite_gpu_tint",
          name: "右·能量球 · 本体染色",
          target_layer_id: "sprite_gpu",
          z_index: 1,
          metric: "gpu.usage",
          tint_palette: "neon_purple",
          tint_range: [20, 95]
        })
      ],
      composite_rules: [
        {
          id: "all_busy",
          name: "全员满载警戒",
          enabled: true,
          match_mode: "all",
          conditions: [
            { metric: "cpu.usage", op: "gte", value: 80 },
            { metric: "mem.usage", op: "gte", value: 85 }
          ],
          show_layers: ["gpu_fire"],
          hide_layers: [],
          override_tint: null,
          trigger_alert_halo: true
        }
      ]
    },
    layerFrames: t2Frames
  };

  // 3. Companion with side props (96x64)
  const t3Frames = new Map<string, { rgba: RgbaBuffer; ms: number }[]>();
  t3Frames.set("cat_main", assetFrames("hero_cat"));
  t3Frames.set("left_mem", assetFrames("prop_mem"));
  t3Frames.set("right_fan", assetFrames("prop_windmill"));
  t3Frames.set("sweat_top", assetFrames("fx_sweat"));

  const t3: SceneTemplate = {
    id: "desk_dashboard",
    name: "主角 + 左右挂件混搭",
    desc: "中间猫耳看 CPU+温度，左侧内存条随内存升降，右侧风车跟转速，额头随时冒汗",
    def: {
      width: 96,
      height: 64,
      layers: [
        makeLayerDef(
          {
            id: "cat_main",
            name: "猫耳主角",
            x: 24,
            y: 10,
            scale: 1.5,
            z_index: 1,
            metric: "cpu.usage",
            playback: "speed",
            speed_range: [0.6, 3.2],
            fps_range: [2.0, 9.0]
          },
          t3Frames.get("cat_main")!
        ),
        makeTintLayerDef({
          id: "cat_main_tint",
          name: "猫耳主角 · 本体染色",
          target_layer_id: "cat_main",
          z_index: 1,
          metric: "temp.cpu",
          tint_palette: "thermal",
          tint_range: [50, 85]
        }),
        makeLayerDef(
          {
            id: "left_mem",
            name: "左侧内存条",
            x: 4,
            y: 26,
            scale: 1.5,
            z_index: 2,
            metric: "mem.usage",
            playback: "level_frame",
            level_range: [30, 95]
          },
          t3Frames.get("left_mem")!
        ),
        makeLayerDef(
          {
            id: "right_fan",
            name: "右侧小风车",
            x: 70,
            y: 26,
            scale: 1.5,
            z_index: 2,
            metric: "fan.cpu",
            fallback: "cpu.usage",
            playback: "speed",
            speed_range: [0.8, 4.0],
            level_range: [0, 100]
          },
          t3Frames.get("right_fan")!
        ),
        makeLayerDef(
          {
            id: "sweat_top",
            name: "额头汗滴",
            x: 56,
            y: 10,
            scale: 1,
            z_index: 3,
            metric: "mem.usage",
            playback: "level_frame",
            level_range: [65, 95],
            visible_gte: 65
          },
          t3Frames.get("sweat_top")!
        )
      ],
      composite_rules: []
    },
    layerFrames: t3Frames
  };

  return [buildStarAquaSceneTemplate(), t1, t2, t3];
}

export function createBlankSceneDef(width = 64, height = 64): SceneDef {
  return {
    width: Math.min(256, Math.max(32, Math.round(width))),
    height: Math.min(256, Math.max(32, Math.round(height))),
    layers: [],
    composite_rules: []
  };
}

export function bakeFallbackTrayFromScene(template: SceneTemplate): BakedTrayStates {
  const isBackgroundLike = (l: SceneLayerDef) =>
    /water|bg|background|frame|glass|backdrop|tank|水位|背景|外壳|边框/i.test(`${l.id} ${l.name}`);
  const isHeroLike = (l: SceneLayerDef) =>
    /hero|star|sprite|pet|cat|drop|main|主角|小灵|星/i.test(`${l.id} ${l.name}`);

  const layersWithFrames = template.def.layers.filter(
    (l) => (l.kind ?? "sprite") !== "tint" && (template.layerFrames.get(l.id)?.length ?? 0) > 0
  );
  const chosenLayer =
    layersWithFrames.find((l) => isHeroLike(l) && !isBackgroundLike(l)) ??
    layersWithFrames.find((l) => !isBackgroundLike(l)) ??
    layersWithFrames[0];

  const heroFrames = chosenLayer ? template.layerFrames.get(chosenLayer.id) ?? [] : [];
  if (heroFrames.length >= 2) {
    const count = Math.min(6, heroFrames.length);
    const sampled: RgbaBuffer[] = [];
    for (let i = 0; i < count; i++) {
      const idx = Math.floor((i * heroFrames.length) / count);
      sampled.push(heroFrames[idx].rgba);
    }
    const cropped = cropToUnionBox(sampled);
    const buildMulti = (ms: number, tintHot: boolean) =>
      cropped.map((raw) => {
        const img16 = normalizeToTraySize(raw, 16, true, "smooth");
        const img24 = normalizeToTraySize(raw, 24, true, "smooth");
        const img32 = normalizeToTraySize(raw, 32, true, "smooth");
        return {
          ms,
          img16: tintHot ? applyMoodTint(img16, "hot") : img16,
          img24: tintHot ? applyMoodTint(img24, "hot") : img24,
          img32: tintHot ? applyMoodTint(img32, "hot") : img32
        };
      });
    return {
      calm: buildMulti(420, false),
      active: buildMulti(320, false),
      intense: buildMulti(250, false),
      hot: buildMulti(280, true),
      fan: buildMulti(250, false)
    };
  }

  const firstFrame = heroFrames[0]?.rgba;
  const thumb16 = firstFrame
    ? preprocessSingleImage(firstFrame, {
        bgMode: "none",
        tolerance: 34,
        addOutline: true,
        scalingMode: "smooth"
      }).base16
    : createRgba(16, 16);

  return bakePixelSafeTrayStates(thumb16);
}
