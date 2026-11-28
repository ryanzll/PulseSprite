import { createRgba, setPixel, type RgbaTuple } from "./builtinProps.ts";
import type { LayerStageDef, SceneLayerDef, SceneTemplate } from "./sceneTypes.ts";
import type { RgbaBuffer } from "./types.ts";

const OUTLINE: RgbaTuple = [18, 22, 38, 255];

function inRoundedRect(x: number, y: number, x0: number, y0: number, x1: number, y1: number, r: number): boolean {
  if (x < x0 || x > x1 || y < y0 || y > y1) return false;
  const cx = Math.min(Math.max(x, x0 + r), x1 - r);
  const cy = Math.min(Math.max(y, y0 + r), y1 - r);
  const dx = x - cx;
  const dy = y - cy;
  return dx * dx + dy * dy <= r * r;
}

function roundedRectDist(x: number, y: number, x0: number, y0: number, x1: number, y1: number, r: number): number {
  const cx = Math.min(Math.max(x, x0 + r), x1 - r);
  const cy = Math.min(Math.max(y, y0 + r), y1 - r);
  const insideX = x >= x0 && x <= x1;
  const insideY = y >= y0 && y <= y1;
  if (insideX && insideY && (x === cx || y === cy)) {
    return -Math.min(x - x0, x1 - x, y - y0, y1 - y);
  }
  return Math.hypot(x - cx, y - cy) - r;
}

function blendPixelOver(dst: RgbaBuffer, x: number, y: number, src: RgbaTuple): void {
  if (x < 0 || y < 0 || x >= dst.width || y >= dst.height || src[3] === 0) return;
  const idx = (y * dst.width + x) * 4;
  const sa = src[3] / 255;
  if (sa >= 1 || dst.data[idx + 3] === 0) {
    dst.data[idx] = src[0];
    dst.data[idx + 1] = src[1];
    dst.data[idx + 2] = src[2];
    dst.data[idx + 3] = src[3];
    return;
  }
  const da = dst.data[idx + 3] / 255;
  const outA = sa + da * (1 - sa);
  if (outA <= 0) return;
  for (let c = 0; c < 3; c++) {
    const sc = src[c] / 255;
    const dc = dst.data[idx + c] / 255;
    dst.data[idx + c] = Math.round(((sc * sa + dc * da * (1 - sa)) / outA) * 255);
  }
  dst.data[idx + 3] = Math.round(outA * 255);
}

/**
 * 1. Full-width Crystal Tank Waterline (64x64, 11 levels x 4 wave frames = 44 frames).
 *    Combines smooth height steps (0%..100%) with continuous 4-frame dual-wave & rising bubbles.
 */
export const WATER_LEVEL_PCTS = [0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100] as const;

export function makeTankWaterFrames(): {
  frames: { rgba: RgbaBuffer; ms: number }[];
  stages: LayerStageDef[];
} {
  const frames: { rgba: RgbaBuffer; ms: number }[] = [];
  const stages: LayerStageDef[] = [];

  const innerX0 = 2;
  const innerY0 = 2;
  const innerX1 = 61;
  const innerY1 = 61;
  const innerR = 10;
  const innerH = innerY1 - innerY0 + 1;

  // Seamless rising underwater bubble anchors (x, baseOffset, speedStep)
  const bubbles = [
    { x: 10, phaseOffset: 0, period: 16 },
    { x: 22, phaseOffset: 6, period: 16 },
    { x: 37, phaseOffset: 11, period: 16 },
    { x: 52, phaseOffset: 3, period: 16 }
  ];

  WATER_LEVEL_PCTS.forEach((pct) => {
    const startIdx = frames.length;
    // Map 0% -> y=60 (bottom gentle ripple), 100% -> cap visual height at 96% for top-wave headroom
    const visualPct = Math.min(pct, 96);
    const baseSurfaceY = innerY1 - Math.round((visualPct / 100) * (innerH - 5)) - 1;

    for (let f = 0; f < 4; f++) {
      const img = createRgba(64, 64);
      const phase = (f / 4) * Math.PI * 2;
      const ampFront = pct === 0 ? 0.9 : pct >= 85 ? 2.1 : 1.5;
      const ampBack = pct === 0 ? 0.7 : 1.3;

      for (let y = innerY0; y <= innerY1; y++) {
        for (let x = innerX0; x <= innerX1; x++) {
          if (!inRoundedRect(x, y, innerX0, innerY0, innerX1, innerY1, innerR)) continue;

          // Subtle frosted capsule backdrop inside the tank
          setPixel(img, x, y, [14, 24, 42, 84]);

          const frontWaveY =
            baseSurfaceY +
            Math.sin(x * 0.21 + phase) * ampFront +
            Math.cos(x * 0.11 - phase) * 0.45;
          const backWaveY =
            baseSurfaceY -
            0.7 +
            Math.sin(x * 0.19 - phase + 1.4) * ampBack;

          // Back translucent wave ridge (gives lush dual-layer depth)
          if (y >= backWaveY && y < frontWaveY) {
            setPixel(img, x, y, [22, 118, 206, 170]);
          }

          // Front filled water column
          if (y >= frontWaveY) {
            const depth = y - frontWaveY;
            if (depth < 1.35) {
              // Sparkling foam crest
              const sparkle = ((x + f * 3) % 7 === 0) ? 255 : 228;
              setPixel(img, x, y, [sparkle, 250, 255, 245]);
            } else if (depth < 2.8) {
              setPixel(img, x, y, [106, 232, 255, 235]);
            } else {
              const depthRatio = Math.min(1, depth / Math.max(8, innerY1 - baseSurfaceY));
              const r = Math.round(42 - 24 * depthRatio);
              const g = Math.round(202 - 104 * depthRatio);
              const b = Math.round(248 - 58 * depthRatio);
              // Gentle diagonal caustic shimmer
              const shimmer = ((x + y * 2 + f * 4) % 19 === 0) && depth < 18 ? 22 : 0;
              setPixel(img, x, y, [
                Math.min(255, r + shimmer),
                Math.min(255, g + shimmer),
                Math.min(255, b + shimmer),
                228
              ]);
            }
          }
        }
      }

      // Rising micro-bubbles strictly inside filled water & capsule
      if (pct >= 15) {
        for (const bub of bubbles) {
          const rise = (bub.phaseOffset + f * 4) % bub.period;
          const by = innerY1 - 2 - rise;
          const bx = bub.x + (rise % 4 < 2 ? 0 : 1);
          const localSurface =
            baseSurfaceY +
            Math.sin(bx * 0.21 + phase) * ampFront +
            Math.cos(bx * 0.11 - phase) * 0.45;
          if (by > localSurface + 3 && inRoundedRect(bx, by, innerX0 + 2, innerY0 + 2, innerX1 - 2, innerY1 - 2, innerR - 2)) {
            blendPixelOver(img, bx, by, [224, 252, 255, 210]);
            blendPixelOver(img, bx + 1, by, [146, 236, 255, 160]);
          }
        }
      }

      frames.push({ rgba: img, ms: 160 });
    }

    stages.push({
      name: `水位 ${pct}%`,
      min_value: pct,
      frame_start: startIdx,
      frame_count: 4,
      fps: pct >= 80 ? 7 : 5
    });
  });

  return { frames, stages };
}

/**
 * 2. Crystal Glass Capsule Frame Overlay (64x64, 1 static frame).
 *    Crisp dark outer rim, glass bevel, top-left specular glare & 25/50/75% ticks.
 */
export function makeGlassCapsuleFrame(): RgbaBuffer {
  const img = createRgba(64, 64);

  for (let y = 0; y < 64; y++) {
    for (let x = 0; x < 64; x++) {
      const d = roundedRectDist(x, y, 1, 1, 62, 62, 11);
      if (d >= -0.9 && d <= 0.65) {
        setPixel(img, x, y, [18, 26, 44, 245]);
      } else if (d >= -1.85 && d < -0.9) {
        // Inner bright crystal glass rim
        const topLeftHighlight = x + y < 64 ? 1 : 0;
        setPixel(
          img,
          x,
          y,
          topLeftHighlight ? [196, 244, 255, 165] : [118, 174, 224, 115]
        );
      }
    }
  }

  // Soft curved top-left specular glass reflection streak
  const glarePts: [number, number, number][] = [
    [6, 14, 150], [6, 13, 180], [6, 12, 190], [6, 11, 190],
    [7, 10, 200], [7, 9, 205], [8, 8, 210], [9, 7, 205],
    [10, 7, 200], [11, 6, 190], [12, 6, 190], [13, 6, 180], [14, 6, 150],
    [8, 13, 100], [9, 11, 110], [11, 9, 110], [13, 8, 100]
  ];
  for (const [gx, gy, ga] of glarePts) {
    setPixel(img, gx, gy, [242, 252, 255, ga]);
  }

  // Left-edge subtle graduation ticks at 75%, 50%, 25%
  for (const ty of [17, 32, 47]) {
    const len = ty === 32 ? 4 : 3;
    for (let dx = 0; dx < len; dx++) {
      setPixel(img, 3 + dx, ty, [224, 246, 255, ty === 32 ? 175 : 130]);
      setPixel(img, 3 + dx, ty + 1, [18, 28, 48, 120]);
    }
  }

  return img;
}

/**
 * 3. Rotating Star-Core Spirit (40x40, 12 frames = full 360° @ 30°/step).
 *    Features chunky 5-pointed rounded star silhouette, golden crown arm tip + sky crystal arm tip,
 *    curved trailing sparkle arc, dark-outline preservation, and cute upright face in the core.
 */
export function makeSpinningStarHeroFrames(): { rgba: RgbaBuffer; ms: number }[] {
  const SIZE = 40;
  const CX = 19.5;
  const CY = 19.5;
  const R_OUT = 15.8;
  const R_IN = 8.4;

  const BODY: RgbaTuple = [52, 224, 214, 255];
  const HIGHLIGHT: RgbaTuple = [182, 255, 250, 255];
  const SHADOW: RgbaTuple = [24, 158, 170, 255];
  const GOLD_TIP: RgbaTuple = [255, 222, 82, 255];
  const GOLD_HI: RgbaTuple = [255, 252, 224, 255];
  const SKY_TIP: RgbaTuple = [108, 206, 255, 255];
  const EYE_DARK: RgbaTuple = [16, 20, 38, 255];
  const EYE_GLINT: RgbaTuple = [255, 255, 255, 255];
  const CHEEK: RgbaTuple = [255, 116, 158, 255];

  const frames: { rgba: RgbaBuffer; ms: number }[] = [];

  for (let f = 0; f < 12; f++) {
    const rot = (f / 12) * Math.PI * 2 - Math.PI / 2; // Arm #0 starts pointing straight UP
    const labels: (string | null)[][] = Array.from({ length: SIZE }, () => Array(SIZE).fill(null));

    for (let y = 0; y < SIZE; y++) {
      for (let x = 0; x < SIZE; x++) {
        let hits = 0;
        for (let sy = 0; sy < 3; sy++) {
          for (let sx = 0; sx < 3; sx++) {
            const px = x + (sx + 0.5) / 3 - CX;
            const py = y + (sy + 0.5) / 3 - CY;
            const rad = Math.hypot(px, py);
            const theta = Math.atan2(py, px);
            const starR = R_IN + (R_OUT - R_IN) * Math.pow(0.5 + 0.5 * Math.cos(5 * (theta - rot)), 1.38);
            if (rad <= starR) hits++;
          }
        }
        if (hits >= 5) {
          const dx = x + 0.5 - CX;
          const dy = y + 0.5 - CY;
          const rad = Math.hypot(dx, dy);
          let rel = (Math.atan2(dy, dx) - rot) % (Math.PI * 2);
          if (rel < 0) rel += Math.PI * 2;

          // Arm #0 is centered at rel=0 (or 2pi); Arm #2 is centered at 4pi/5 (~2.513 rad)
          const dArm0 = Math.min(rel, Math.PI * 2 - rel);
          const dArm2 = Math.abs(rel - (Math.PI * 4) / 5);

          if (dArm0 < 0.34 && rad > 10.8) {
            labels[y][x] = rad > 13.3 && dx + dy < 2 ? "GH" : "G";
          } else if (dArm2 < 0.32 && rad > 11.4) {
            labels[y][x] = "K";
          } else if (dx + dy < -5.2 && rad > 5.0) {
            labels[y][x] = "H";
          } else if (dy > 5.2 && rad > 5.5) {
            labels[y][x] = "S";
          } else {
            labels[y][x] = "B";
          }
        }
      }
    }

    const buf = createRgba(SIZE, SIZE);
    const tokMap: Record<string, RgbaTuple> = {
      B: BODY,
      H: HIGHLIGHT,
      S: SHADOW,
      G: GOLD_TIP,
      GH: GOLD_HI,
      K: SKY_TIP
    };

    // 4-neighbor auto-outline + fill
    const dirs = [[1, 0], [-1, 0], [0, 1], [0, -1]];
    for (let y = 0; y < SIZE; y++) {
      for (let x = 0; x < SIZE; x++) {
        const tok = labels[y][x];
        if (tok) {
          setPixel(buf, x, y, tokMap[tok]);
        } else {
          let touches = false;
          for (const [ox, oy] of dirs) {
            const nx = x + ox;
            const ny = y + oy;
            if (nx >= 0 && ny >= 0 && nx < SIZE && ny < SIZE && labels[ny][nx] !== null) {
              touches = true;
              break;
            }
          }
          if (touches) setPixel(buf, x, y, OUTLINE);
        }
      }
    }

    // Motion-trail sparkle dots orbiting just behind golden Arm #0 so rotation sweep pops!
    for (const [lag, radTrail, isBright] of [
      [0.44, 16.8, true],
      [0.72, 16.2, false]
    ] as [number, number, boolean][]) {
      const ta = rot - lag;
      const tx = Math.round(CX + Math.cos(ta) * radTrail);
      const ty = Math.round(CY + Math.sin(ta) * radTrail);
      if (tx >= 1 && tx < SIZE - 1 && ty >= 1 && ty < SIZE - 1 && !labels[ty][tx]) {
        setPixel(buf, tx, ty, isBright ? GOLD_HI : GOLD_TIP);
        setPixel(buf, tx - 1, ty, OUTLINE);
        setPixel(buf, tx + 1, ty, OUTLINE);
        setPixel(buf, tx, ty - 1, OUTLINE);
        setPixel(buf, tx, ty + 1, OUTLINE);
        setPixel(buf, tx, ty, isBright ? GOLD_HI : GOLD_TIP);
      }
    }

    // Upright cute face centered inside core (x: 15..24, y: 17..24)
    const eyeY = 18;
    const isBlink = f === 6;
    if (isBlink) {
      // Joyful curved blink ^_^
      for (const ex of [15, 16, 17, 22, 23, 24]) {
        setPixel(buf, ex, eyeY + 1, EYE_DARK);
      }
    } else {
      for (const ex of [15, 23]) {
        for (let dy = 0; dy < 3; dy++) {
          for (let dx = 0; dx < 2; dx++) {
            setPixel(buf, ex + dx, eyeY + dy, EYE_DARK);
          }
        }
        setPixel(buf, ex, eyeY, EYE_GLINT);
      }
    }

    // Rosy cheeks & tiny dark smile
    setPixel(buf, 14, 21, CHEEK);
    setPixel(buf, 15, 21, CHEEK);
    setPixel(buf, 24, 21, CHEEK);
    setPixel(buf, 25, 21, CHEEK);
    setPixel(buf, 19, 22, EYE_DARK);
    setPixel(buf, 20, 22, EYE_DARK);

    frames.push({ rgba: buf, ms: 160 });
  }

  return frames;
}

/**
 * 4. Colorful 4-Blade Origami Pinwheel (22x22, 8 frames = full 360° @ 45°/step).
 *    Sky-blue, Sunny-gold, Coral-pink, Mint-emerald sails with white fold glints & wooden stick.
 */
export function makeColorfulPinwheelFrames(): { rgba: RgbaBuffer; ms: number }[] {
  const SIZE = 22;
  const CX = 10.5;
  const CY = 10.0;
  const BLADE_LEN = 8.4;

  const SAIL_COLORS: RgbaTuple[] = [
    [64, 188, 255, 255],  // Sky blue
    [255, 210, 56, 255],  // Sunny gold
    [255, 102, 148, 255], // Coral pink
    [54, 222, 156, 255]   // Mint emerald
  ];
  const SAIL_HI: RgbaTuple[] = [
    [198, 242, 255, 255],
    [255, 248, 190, 255],
    [255, 208, 226, 255],
    [194, 255, 232, 255]
  ];
  const STICK_WOOD: RgbaTuple = [184, 128, 72, 255];
  const HUB_GOLD: RgbaTuple = [255, 234, 108, 255];

  const frames: { rgba: RgbaBuffer; ms: number }[] = [];

  for (let f = 0; f < 8; f++) {
    const rot = (f / 8) * Math.PI * 2;
    const img = createRgba(SIZE, SIZE);

    // 1. Draw wooden handle stem angled cleanly toward bottom-right
    for (let t = 0; t <= 11; t++) {
      const sx = Math.round(CX + t * 0.45);
      const sy = Math.round(CY + t * 0.95);
      if (sx >= 1 && sx < SIZE - 1 && sy >= 1 && sy < SIZE - 1) {
        setPixel(img, sx - 1, sy, OUTLINE);
        setPixel(img, sx + 1, sy, OUTLINE);
        setPixel(img, sx, sy + 1, OUTLINE);
        setPixel(img, sx, sy, STICK_WOOD);
      }
    }

    // 2. Rasterize 4 distinct pinwheel blades via supersampling + auto-outline
    const bladeGrid: number[][] = Array.from({ length: SIZE }, () => Array(SIZE).fill(-1));
    const hiGrid: boolean[][] = Array.from({ length: SIZE }, () => Array(SIZE).fill(false));

    for (let y = 0; y < SIZE; y++) {
      for (let x = 0; x < SIZE; x++) {
        const counts = [0, 0, 0, 0];
        let hiCount = 0;
        for (let sy = 0; sy < 3; sy++) {
          for (let sx = 0; sx < 3; sx++) {
            const px = x + (sx + 0.5) / 3 - CX;
            const py = y + (sy + 0.5) / 3 - CY;
            const r = Math.hypot(px, py);
            if (r < 1.2 || r > BLADE_LEN) continue;
            const ang = Math.atan2(py, px);
            for (let k = 0; k < 4; k++) {
              const bladeBase = rot + (k * Math.PI) / 2;
              let diff = ang - bladeBase;
              while (diff <= -Math.PI) diff += Math.PI * 2;
              while (diff > Math.PI) diff -= Math.PI * 2;
              // Asymmetric swept origami sail wedge (curves toward rotation)
              const maxSpan = 0.68 * (1 - 0.35 * (r / BLADE_LEN));
              if (diff >= -0.14 && diff <= maxSpan) {
                counts[k]++;
                if (diff < 0.14 && r > 2.2 && r < BLADE_LEN - 1.5) hiCount++;
              }
            }
          }
        }
        let bestK = -1;
        let bestHits = 4;
        for (let k = 0; k < 4; k++) {
          if (counts[k] > bestHits) {
            bestHits = counts[k];
            bestK = k;
          }
        }
        bladeGrid[y][x] = bestK;
        hiGrid[y][x] = hiCount >= 4;
      }
    }

    const dirs = [[1, 0], [-1, 0], [0, 1], [0, -1]];
    for (let y = 0; y < SIZE; y++) {
      for (let x = 0; x < SIZE; x++) {
        const bk = bladeGrid[y][x];
        if (bk >= 0) {
          setPixel(img, x, y, hiGrid[y][x] ? SAIL_HI[bk] : SAIL_COLORS[bk]);
        } else {
          let touches = false;
          for (const [ox, oy] of dirs) {
            const nx = x + ox;
            const ny = y + oy;
            if (nx >= 0 && ny >= 0 && nx < SIZE && ny < SIZE && bladeGrid[ny][nx] >= 0) {
              touches = true;
              break;
            }
          }
          if (touches) setPixel(img, x, y, OUTLINE);
        }
      }
    }

    // 3. Center rivet hub (3x3 outlined gold button)
    const cxI = Math.round(CX);
    const cyI = Math.round(CY);
    for (let dy = -1; dy <= 1; dy++) {
      for (let dx = -1; dx <= 1; dx++) {
        const edge = Math.abs(dx) === 1 && Math.abs(dy) === 1;
        setPixel(img, cxI + dx, cyI + dy, edge ? OUTLINE : HUB_GOLD);
      }
    }
    setPixel(img, cxI, cyI, [255, 255, 240, 255]);

    frames.push({ rgba: img, ms: 150 });
  }

  return frames;
}

export function makeTankWaterPreviewFrames(): { rgba: RgbaBuffer; ms: number }[] {
  const { frames } = makeTankWaterFrames();
  // Return the 50% level (stage index 5 -> frames 20..23) for quick preview in builtin assets
  return frames.slice(20, 24);
}

function makeLayer(
  partial: Partial<SceneLayerDef> & { id: string; name: string },
  frames: { rgba: RgbaBuffer; ms: number }[]
): SceneLayerDef {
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

export function buildStarAquaSceneTemplate(): SceneTemplate {
  const water = makeTankWaterFrames();
  const hero = makeSpinningStarHeroFrames();
  const pinwheel = makeColorfulPinwheelFrames();
  const glass = [{ rgba: makeGlassCapsuleFrame(), ms: 1000 }];

  const layerFrames = new Map<string, { rgba: RgbaBuffer; ms: number }[]>();
  layerFrames.set("waterline", water.frames);
  layerFrames.set("hero_star", hero);
  layerFrames.set("prop_pinwheel", pinwheel);
  layerFrames.set("glass_frame", glass);

  return {
    id: "star_aqua_tank",
    name: "星核水境（旋转星灵 · 温度变色 · 全宽水位 · 风车）",
    desc: "五角星灵随 CPU 越忙转越快，颜色随温度由青→金→红渐变；全宽双层波浪水位线随内存平滑升降，右下四叶风车跟风扇转速（缺传感器自动跟温度）",
    def: {
      width: 64,
      height: 64,
      layers: [
        makeLayer(
          {
            id: "waterline",
            name: "全宽内存水位线",
            x: 0,
            y: 0,
            scale: 1,
            z_index: 0,
            opacity: 1,
            metric: "mem.usage",
            playback: "stage_anim",
            stages: water.stages,
            tint_metric: null,
            tint_palette: "none",
            tint_stops: []
          },
          water.frames
        ),
        makeLayer(
          {
            id: "hero_star",
            name: "旋转星核小灵",
            x: 9,
            y: 9,
            scale: 1,
            z_index: 1,
            opacity: 1,
            metric: "cpu.usage",
            fallback: "mem.usage",
            playback: "speed",
            speed_range: [0.45, 3.8],
            fps_range: [2.8, 10.0]
          },
          hero
        ),
        makeLayer(
          {
            id: "hero_tint",
            name: "星核本体染色",
            kind: "tint",
            target_layer_id: "hero_star",
            z_index: 1,
            opacity: 1,
            metric: "temp.cpu",
            playback: "loop",
            tint_metric: null,
            tint_palette: "custom",
            tint_range: [45, 85],
            tint_stops: [
              { value: 40, color: "#36e0d6", strength: 0 },
              { value: 56, color: "#ffe448", strength: 0.56 },
              { value: 70, color: "#ff8624", strength: 0.76 },
              { value: 85, color: "#ff2a38", strength: 0.88 }
            ]
          },
          []
        ),
        makeLayer(
          {
            id: "prop_pinwheel",
            name: "四叶散热风车",
            x: 40,
            y: 39,
            scale: 1,
            z_index: 2,
            opacity: 1,
            metric: "fan.cpu",
            fallback: "temp.cpu",
            playback: "speed",
            level_range: [0, 4000],
            speed_range: [0.45, 4.2],
            fps_range: [2.8, 10.0]
          },
          pinwheel
        ),
        makeLayer(
          {
            id: "glass_frame",
            name: "水晶玻璃水箱外壳",
            x: 0,
            y: 0,
            scale: 1,
            z_index: 3,
            opacity: 1,
            metric: null,
            playback: "loop"
          },
          glass
        )
      ],
      composite_rules: [
        {
          id: "comp_high_heat",
          name: "高载高温警戒",
          enabled: true,
          match_mode: "all",
          conditions: [
            { metric: "cpu.usage", op: "gte", value: 85 },
            { metric: "temp.cpu", op: "gte", value: 80 }
          ],
          show_layers: [],
          hide_layers: [],
          override_tint: null,
          trigger_alert_halo: true
        }
      ]
    },
    layerFrames
  };
}
