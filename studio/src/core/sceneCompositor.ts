import { blendTintPixelTs, cloneRgba, createRgba, setPixel } from "./builtinProps.ts";
import type { SimSnapshotMap } from "./resolverPreview.ts";
import type { SceneDef, SceneLayerDef, TintPalette, TintStopDef } from "./sceneTypes.ts";
import type { RgbaBuffer } from "./types.ts";

export interface SceneRenderOutput {
  canvas: RgbaBuffer;
  activeComposites: string[];
  isHot: boolean;
  isAlert: boolean;
}

function normalizedRange(val: number, range: [number, number]): number {
  const lo = range[0];
  const hi = range[1] > range[0] ? range[1] : range[0] + 1;
  return Math.max(0, Math.min(1, (val - lo) / (hi - lo)));
}

export function parseHexRgbTs(hex: string): [number, number, number] | null {
  const trimmed = hex.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{6}$/.test(trimmed)) return null;
  return [
    parseInt(trimmed.slice(0, 2), 16),
    parseInt(trimmed.slice(2, 4), 16),
    parseInt(trimmed.slice(4, 6), 16)
  ];
}

function blendTintRgbTs(img: RgbaBuffer, targetRgb: [number, number, number], strength: number): RgbaBuffer {
  const s = Math.max(0, Math.min(1, strength));
  if (s <= 0.01) return cloneRgba(img);
  const out = cloneRgba(img);
  for (let i = 0; i < out.data.length; i += 4) {
    if (out.data[i + 3] === 0) continue;
    if (out.data[i] < 64 && out.data[i + 1] < 64 && out.data[i + 2] < 64) continue;
    const [nr, ng, nb] = blendTintPixelTs(out.data[i], out.data[i + 1], out.data[i + 2], targetRgb, s);
    out.data[i] = nr;
    out.data[i + 1] = ng;
    out.data[i + 2] = nb;
  }
  return out;
}

export function applyCustomTintStopsTs(img: RgbaBuffer, stops: TintStopDef[], val: number): RgbaBuffer {
  const valid = stops
    .map((s) => {
      const rgb = parseHexRgbTs(s.color);
      return rgb ? { value: s.value, rgb, strength: Math.max(0, Math.min(1, s.strength)) } : null;
    })
    .filter((s): s is { value: number; rgb: [number, number, number]; strength: number } => s !== null)
    .sort((a, b) => a.value - b.value);

  if (valid.length === 0) return cloneRgba(img);

  let targetRgb: [number, number, number];
  let strength: number;

  if (val <= valid[0].value) {
    targetRgb = valid[0].rgb;
    strength = valid[0].strength;
  } else if (val >= valid[valid.length - 1].value) {
    const last = valid[valid.length - 1];
    targetRgb = last.rgb;
    strength = last.strength;
  } else {
    targetRgb = valid[0].rgb;
    strength = valid[0].strength;
    for (let i = 0; i < valid.length - 1; i++) {
      const a = valid[i];
      const b = valid[i + 1];
      if (val <= b.value) {
        const span = Math.max(1e-9, b.value - a.value);
        const t = Math.max(0, Math.min(1, (val - a.value) / span));
        targetRgb = [
          a.rgb[0] + (b.rgb[0] - a.rgb[0]) * t,
          a.rgb[1] + (b.rgb[1] - a.rgb[1]) * t,
          a.rgb[2] + (b.rgb[2] - a.rgb[2]) * t
        ];
        strength = a.strength + (b.strength - a.strength) * t;
        break;
      }
    }
  }

  return blendTintRgbTs(img, targetRgb, strength);
}

export function applyPaletteTintTs(img: RgbaBuffer, palette: TintPalette, ratio: number): RgbaBuffer {
  const r = Math.max(0, Math.min(1, ratio));
  if (palette === "none" || palette === "custom" || r <= 0.01) return cloneRgba(img);

  let targetRgb: [number, number, number];
  let strength: number;

  if (palette === "thermal") {
    if (r < 0.5) {
      const t = r * 2;
      targetRgb = [255, 175 - 45 * t, 64 - 20 * t];
      strength = 0.36 * t;
    } else {
      const t = (r - 0.5) * 2;
      targetRgb = [255, 130 - 74 * t, 44];
      strength = 0.24 + 0.34 * t;
    }
  } else if (palette === "cool_blue") {
    targetRgb = [72, 184, 255];
    strength = 0.45 * r;
  } else if (palette === "neon_purple") {
    targetRgb = [202, 96, 255];
    strength = 0.46 * r;
  } else if (palette === "alert_red") {
    targetRgb = [255, 58, 54];
    strength = 0.52 * r;
  } else {
    if (r < 0.65) {
      targetRgb = [56, 218, 138];
      strength = 0.34;
    } else {
      const t = (r - 0.65) / 0.35;
      targetRgb = [56 + 194 * t, 218 - 140 * t, 138 - 90 * t];
      strength = 0.38 + 0.16 * t;
    }
  }

  return blendTintRgbTs(img, targetRgb, strength);
}

function blitScaledOver(
  dst: RgbaBuffer,
  src: RgbaBuffer,
  offX: number,
  offY: number,
  scale: number,
  opacity: number
): void {
  const s = Math.max(0.25, Math.min(8, scale));
  const op = Math.max(0, Math.min(1, opacity));
  if (op <= 0 || src.width === 0 || src.height === 0) return;

  const dstW = Math.max(1, Math.round(src.width * s));
  const dstH = Math.max(1, Math.round(src.height * s));

  for (let dy = 0; dy < dstH; dy++) {
    const py = offY + dy;
    if (py < 0 || py >= dst.height) continue;
    const sy = Math.min(src.height - 1, Math.floor((dy * src.height) / dstH));
    for (let dx = 0; dx < dstW; dx++) {
      const px = offX + dx;
      if (px < 0 || px >= dst.width) continue;
      const sx = Math.min(src.width - 1, Math.floor((dx * src.width) / dstW));
      const si = (sy * src.width + sx) * 4;
      const sa = (src.data[si + 3] / 255) * op;
      if (sa <= 0) continue;

      const di = (py * dst.width + px) * 4;
      if (sa >= 1) {
        setPixel(dst, px, py, [src.data[si], src.data[si + 1], src.data[si + 2], 255]);
        continue;
      }
      const da = dst.data[di + 3] / 255;
      const outA = sa + da * (1 - sa);
      if (outA <= 0) continue;
      for (let c = 0; c < 3; c++) {
        const sc = src.data[si + c] / 255;
        const dc = dst.data[di + c] / 255;
        dst.data[di + c] = Math.round(((sc * sa + dc * da * (1 - sa)) / outA) * 255);
      }
      dst.data[di + 3] = Math.round(outA * 255);
    }
  }
}

function cleanTargetLayerId(raw: string | null | undefined): string | null {
  const trimmed = (raw ?? "").trim();
  if (!trimmed || trimmed === "__all__") return null;
  return trimmed;
}

function evalLayerVisibilityTs(
  layer: SceneLayerDef,
  snap: SimSnapshotMap,
  forcedShow: Set<string>,
  forcedHide: Set<string>
): { visible: boolean; isForced: boolean; hasVal: boolean; val: number; usedFallback: boolean; reading?: SimSnapshotMap[string] } {
  if (!layer.enabled || forcedHide.has(layer.id)) {
    return { visible: false, isForced: false, hasVal: false, val: 0, usedFallback: false };
  }
  const isForced = forcedShow.has(layer.id);
  if (layer.only_when_composite && !isForced) {
    return { visible: false, isForced, hasVal: false, val: 0, usedFallback: false };
  }
  const primaryMetric = (layer.kind ?? "sprite") === "tint" ? layer.metric || layer.tint_metric : layer.metric;
  let reading = primaryMetric ? snap[primaryMetric] : undefined;
  let usedFallback = false;
  if ((!reading || !reading.available) && layer.fallback) {
    reading = snap[layer.fallback];
    usedFallback = true;
  }
  const hasVal = Boolean(reading && reading.available);
  const val = reading && reading.available ? reading.value : 0;

  if (!isForced) {
    if (layer.visible_gte !== null && (!hasVal || val < layer.visible_gte)) {
      return { visible: false, isForced, hasVal, val, usedFallback, reading };
    }
    if (layer.visible_lte !== null && (!hasVal || val > layer.visible_lte)) {
      return { visible: false, isForced, hasVal, val, usedFallback, reading };
    }
  }
  return { visible: true, isForced, hasVal, val, usedFallback, reading };
}

function applyTintFromLayerTs(
  raw: RgbaBuffer,
  layer: SceneLayerDef,
  snap: SimSnapshotMap,
  parentHasVal: boolean,
  parentVal: number,
  overrideTint: TintPalette | null
): { image: RgbaBuffer; hot: boolean } {
  const effPal = overrideTint ?? layer.tint_palette;
  if (effPal === "none") return { image: raw, hot: false };

  const isTintLayer = (layer.kind ?? "sprite") === "tint";
  const effectiveMetric = isTintLayer ? layer.metric || layer.tint_metric : layer.tint_metric || layer.metric;
  const hasTintBinding = Boolean(effectiveMetric);
  let resolvedTintVal: number | null = null;
  if (!overrideTint) {
    if (isTintLayer) {
      if (effectiveMetric) {
        const tr = snap[effectiveMetric];
        if (tr && tr.available) resolvedTintVal = tr.value;
      }
    } else if (layer.tint_metric) {
      const tr = snap[layer.tint_metric];
      if (tr && tr.available) resolvedTintVal = tr.value;
    } else if (layer.metric && parentHasVal) {
      resolvedTintVal = parentVal;
    }
  }

  if (effPal === "custom" && !overrideTint) {
    const stops = layer.tint_stops ?? [];
    if (stops.length > 0) {
      if (resolvedTintVal !== null) {
        return { image: applyCustomTintStopsTs(raw, stops, resolvedTintVal), hot: false };
      }
      if (!hasTintBinding) {
        const fallbackVal = stops.reduce((m, s) => Math.max(m, s.value), Number.NEGATIVE_INFINITY);
        return { image: applyCustomTintStopsTs(raw, stops, fallbackVal), hot: false };
      }
    }
    return { image: raw, hot: false };
  }

  let tRatio = 0;
  if (overrideTint) {
    tRatio = 1;
  } else if (resolvedTintVal !== null) {
    tRatio = normalizedRange(resolvedTintVal, layer.tint_range);
  } else if (!hasTintBinding) {
    tRatio = 0.8;
  }
  const hot = (effPal === "thermal" || effPal === "alert_red") && tRatio >= 0.72;
  return { image: applyPaletteTintTs(raw, effPal, tRatio), hot };
}

export class ScenePreviewEngine {
  private layerElapsedMs = new Map<string, number>();

  reset(): void {
    this.layerElapsedMs.clear();
  }

  render(
    def: SceneDef,
    layerFrames: Map<string, { rgba: RgbaBuffer; ms: number }[]>,
    snap: SimSnapshotMap,
    dtMs: number
  ): SceneRenderOutput {
    const forcedShow = new Set<string>();
    const forcedHide = new Set<string>();
    let overrideTint: TintPalette | null = null;
    const activeComposites: string[] = [];
    let isAlert = false;

    for (const rule of def.composite_rules) {
      if (!rule.enabled || rule.conditions.length === 0) continue;
      let allHit = true;
      let anyHit = false;
      for (const c of rule.conditions) {
        const r = snap[c.metric];
        const hit = Boolean(r && r.available && (c.op === "gte" ? r.value >= c.value : r.value <= c.value));
        if (hit) anyHit = true;
        else allHit = false;
      }
      const matched = rule.match_mode === "all" ? allHit : anyHit;
      if (matched) {
        activeComposites.push(rule.name);
        for (const id of rule.show_layers) forcedShow.add(id);
        for (const id of rule.hide_layers) forcedHide.add(id);
        if (rule.override_tint) overrideTint = rule.override_tint;
        if (rule.trigger_alert_halo) isAlert = true;
      }
    }

    const sortedLayers: SceneLayerDef[] = [...def.layers].sort((a, b) => a.z_index - b.z_index);
    const targetedTints = new Map<string, SceneLayerDef[]>();
    for (const layer of sortedLayers) {
      if ((layer.kind ?? "sprite") !== "tint") continue;
      const tid = cleanTargetLayerId(layer.target_layer_id);
      if (!tid) continue;
      const gate = evalLayerVisibilityTs(layer, snap, forcedShow, forcedHide);
      if (!gate.visible) continue;
      const list = targetedTints.get(tid) ?? [];
      list.push(layer);
      targetedTints.set(tid, list);
    }

    const canvas = createRgba(def.width, def.height);
    let isHot = false;

    for (const layer of sortedLayers) {
      const gate = evalLayerVisibilityTs(layer, snap, forcedShow, forcedHide);
      if (!gate.visible) continue;

      if ((layer.kind ?? "sprite") === "tint") {
        if (cleanTargetLayerId(layer.target_layer_id) === null) {
          const { image, hot } = applyTintFromLayerTs(
            canvas,
            layer,
            snap,
            gate.hasVal,
            gate.val,
            overrideTint
          );
          canvas.data.set(image.data);
          if (hot) isHot = true;
        }
        continue;
      }

      const { isForced, hasVal, val, usedFallback, reading } = gate;

      const frames = layerFrames.get(layer.id);
      if (!frames || frames.length === 0) continue;

      const ratio = hasVal
        ? usedFallback
          ? Math.max(0, Math.min(1, reading!.ratio))
          : normalizedRange(val, layer.level_range)
        : 0;
      let frameIdx = 0;

      if (layer.playback === "level_frame") {
        frameIdx =
          frames.length === 1 ? 0 : Math.min(frames.length - 1, Math.round(ratio * (frames.length - 1)));
      } else if (layer.playback === "stage_anim" && layer.stages && layer.stages.length > 0) {
        let matched = null as (typeof layer.stages)[number] | null;
        if (hasVal) {
          for (const st of layer.stages) {
            if (val >= st.min_value && (!matched || st.min_value >= matched.min_value)) {
              matched = st;
            }
          }
        }
        if (!matched) {
          if (isForced) {
            matched = layer.stages.reduce((lo, st) => (st.min_value < lo.min_value ? st : lo), layer.stages[0]);
          } else {
            continue;
          }
        }
        if (matched.frame_count === 0 || matched.frame_start >= frames.length) {
          continue;
        }
        const start = Math.min(matched.frame_start, Math.max(0, frames.length - 1));
        const end = Math.min(frames.length, start + matched.frame_count);
        const slice = frames.slice(start, end);
        if (slice.length === 0) continue;

        let offset = 0;
        if (matched.fps && matched.fps > 0) {
          const clampedFps = Math.max(0.5, Math.min(20, matched.fps));
          const frameMs = 1000 / clampedFps;
          const totalMs = Math.max(1, frameMs * slice.length);
          const prev = this.layerElapsedMs.get(layer.id) ?? 0;
          const nextElapsed = (prev + dtMs) % totalMs;
          this.layerElapsedMs.set(layer.id, nextElapsed);
          offset = Math.min(slice.length - 1, Math.floor(nextElapsed / frameMs));
        } else {
          const totalMs = Math.max(1, slice.reduce((acc, f) => acc + Math.max(80, f.ms), 0));
          const prev = this.layerElapsedMs.get(layer.id) ?? 0;
          const nextElapsed = (prev + dtMs) % totalMs;
          this.layerElapsedMs.set(layer.id, nextElapsed);
          let rem = nextElapsed;
          for (let i = 0; i < slice.length; i++) {
            const d = Math.max(80, slice[i].ms);
            if (rem < d) {
              offset = i;
              break;
            }
            rem -= d;
          }
        }
        frameIdx = start + offset;
      } else if (
        layer.playback === "speed" &&
        Array.isArray(layer.fps_range) &&
        layer.fps_range.length === 2
      ) {
        const lo = Math.max(0.5, Math.min(10, Number(layer.fps_range[0]) || 0.5));
        const hi = Math.max(lo, Math.min(10, Number(layer.fps_range[1]) || lo));
        const targetFps = Math.max(0.5, Math.min(10, lo + (hi - lo) * ratio));
        const frameMs = 1000 / targetFps;
        const totalMs = Math.max(1, frameMs * frames.length);
        const prev = this.layerElapsedMs.get(layer.id) ?? 0;
        const nextElapsed = (prev + dtMs) % totalMs;
        this.layerElapsedMs.set(layer.id, nextElapsed);
        frameIdx = Math.min(frames.length - 1, Math.floor(nextElapsed / frameMs));
      } else {
        const mult =
          layer.playback === "speed"
            ? layer.speed_range[0] + (Math.max(layer.speed_range[0], layer.speed_range[1]) - layer.speed_range[0]) * ratio
            : 1;
        const totalMs = Math.max(
          1,
          frames.reduce((acc, f) => acc + Math.max(80, f.ms), 0)
        );
        const prev = this.layerElapsedMs.get(layer.id) ?? 0;
        const nextElapsed = (prev + dtMs * Math.max(0.2, mult)) % totalMs;
        this.layerElapsedMs.set(layer.id, nextElapsed);
        let rem = nextElapsed;
        for (let i = 0; i < frames.length; i++) {
          const d = Math.max(80, frames[i].ms);
          if (rem < d) {
            frameIdx = i;
            break;
          }
          rem -= d;
        }
      }

      const raw = frames[frameIdx % frames.length].rgba;
      const activeTargetedTints = targetedTints.get(layer.id) ?? [];
      const firstPass = applyTintFromLayerTs(
        raw,
        layer,
        snap,
        hasVal,
        val,
        activeTargetedTints.length > 0 ? null : overrideTint
      );
      let sprite = firstPass.image;
      if (firstPass.hot) isHot = true;
      for (const tintLayer of activeTargetedTints) {
        const nextPass = applyTintFromLayerTs(sprite, tintLayer, snap, hasVal, val, overrideTint);
        sprite = nextPass.image;
        if (nextPass.hot) isHot = true;
      }

      let effOpacity = layer.opacity;
      if (layer.opacity_metric) {
        const or = snap[layer.opacity_metric];
        if (or && or.available) {
          const opRatio = normalizedRange(or.value, layer.opacity_metric_range ?? [0, 100]);
          const outRange = layer.opacity_output_range ?? [0.2, 1.0];
          const factor = Math.max(0, Math.min(1, outRange[0] + (outRange[1] - outRange[0]) * opRatio));
          effOpacity *= factor;
        }
      }

      blitScaledOver(canvas, sprite, layer.x, layer.y, layer.scale, effOpacity);
    }

    return { canvas, activeComposites, isHot, isAlert };
  }
}
