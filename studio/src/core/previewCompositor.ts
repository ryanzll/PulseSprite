import { applyMoodTint, blendSourceOver, cloneRgba, scaleNearest } from "./builtinProps.ts";
import type { BakedTrayFrame, FillStyle, MoodTintLevel, RgbaBuffer, TrayStateName } from "./types.ts";

export type PreviewDisplaySize = 16 | 20 | 24 | 32;

export interface CompositedPreviewFrame {
  image: RgbaBuffer;
  ms: number;
}

function gcd(a: number, b: number): number {
  let x = Math.abs(a);
  let y = Math.abs(b);
  while (y !== 0) {
    const t = y;
    y = x % y;
    x = t;
  }
  return Math.max(1, x);
}

function lcmCapped(a: number, b: number, cap: number): number {
  if (a === 0 || b === 0) return Math.max(1, a, b);
  return Math.max(1, Math.min(cap, (a / gcd(a, b)) * b));
}

export function parseHexRgb(hex: string): [number, number, number] {
  const trimmed = String(hex || "").trim().replace(/^#/, "");
  if (/^[0-9a-fA-F]{6}$/.test(trimmed)) {
    return [
      parseInt(trimmed.slice(0, 2), 16),
      parseInt(trimmed.slice(2, 4), 16),
      parseInt(trimmed.slice(4, 6), 16)
    ];
  }
  if (/^[0-9a-fA-F]{3}$/.test(trimmed)) {
    return [
      parseInt(trimmed[0] + trimmed[0], 16),
      parseInt(trimmed[1] + trimmed[1], 16),
      parseInt(trimmed[2] + trimmed[2], 16)
    ];
  }
  return [54, 215, 207];
}

export function normalizeHexColor(hex: string): string {
  const [r, g, b] = parseHexRgb(hex);
  const toHex = (n: number) => Math.min(255, Math.max(0, n)).toString(16).padStart(2, "0");
  return `#${toHex(r)}${toHex(g)}${toHex(b)}`;
}

export function applyTrayFill(
  img: RgbaBuffer,
  style: FillStyle,
  fillLevel: number,
  fillColor: string,
  wavePhase = 0
): RgbaBuffer {
  if (style === "none" || img.width === 0 || img.height === 0) {
    return cloneRgba(img);
  }

  const level = Math.max(0, Math.min(8, Math.round(fillLevel)));
  const w = img.width;
  const h = img.height;
  const waterRows = Math.floor((h * level) / 8);
  const surfaceY = Math.max(0, h - waterRows);
  const [r, g, b] = parseHexRgb(fillColor);
  const surfR = Math.min(255, r + 48);
  const surfG = Math.min(255, g + 48);
  const surfB = Math.min(255, b + 48);
  const spkR = Math.min(255, r + 85);
  const spkG = Math.min(255, g + 85);
  const spkB = Math.min(255, b + 85);

  const period = Math.max(4, Math.floor(w / 2));
  const step = Math.max(1, Math.floor(period / 4));
  const phaseShift = (Math.max(0, wavePhase) * step) % period;
  const colSurface = (x: number): { colY: number; sparkle: boolean } => {
    if (level === 0) return { colY: h, sparkle: false };
    const wavePos = (x + phaseShift) % period;
    if (level >= 8) return { colY: 0, sparkle: wavePos === 0 };
    const dy = wavePos < Math.floor(period / 2) ? 0 : 1;
    return { colY: Math.min(h - 1, surfaceY + dy), sparkle: wavePos === Math.floor(period / 4) };
  };

  if (style === "backdrop") {
    if (waterRows <= 0) {
      return cloneRgba(img);
    }
    const inSoftWaterMask = (x: number, y: number): boolean => {
      const dx = Math.min(x, w - 1 - x);
      const dy = Math.min(y, h - 1 - y);
      if (w <= 18) {
        return !(dx === 0 && dy === 0);
      }
      return dx + dy >= 2;
    };
    const water: RgbaBuffer = {
      width: w,
      height: h,
      data: new Uint8ClampedArray(w * h * 4)
    };
    for (let x = 0; x < w; x++) {
      const { colY, sparkle } = colSurface(x);
      for (let y = colY; y < h; y++) {
        if (!inSoftWaterMask(x, y)) continue;
        const isSurface = y === colY;
        const shade = !isSurface && y + 2 >= h ? 14 : 0;
        const wr = isSurface ? (sparkle ? spkR : surfR) : Math.max(0, r - shade);
        const wg = isSurface ? (sparkle ? spkG : surfG) : Math.max(0, g - shade);
        const wb = isSurface ? (sparkle ? spkB : surfB) : Math.max(0, b - shade);
        const wa = isSurface ? (sparkle ? 250 : 238) : 160;
        const idx = (y * w + x) * 4;
        water.data[idx] = wr;
        water.data[idx + 1] = wg;
        water.data[idx + 2] = wb;
        water.data[idx + 3] = wa;
      }
    }
    return blendSourceOver(water, img);
  }

  // Hollow Body Fill with crisp frosted-glass inner rim
  const out = cloneRgba(img);
  const d = out.data;
  const src = img.data;
  const isDarkOrEmpty = (nx: number, ny: number): boolean => {
    if (nx < 0 || ny < 0 || nx >= w || ny >= h) return true;
    const nidx = (ny * w + nx) * 4;
    const na = src[nidx + 3];
    return na === 0 || (src[nidx] < 64 && src[nidx + 1] < 64 && src[nidx + 2] < 64);
  };
  for (let x = 0; x < w; x++) {
    const { colY, sparkle } = colSurface(x);
    for (let y = 0; y < h; y++) {
      const idx = (y * w + x) * 4;
      const alpha = d[idx + 3];
      if (alpha === 0) continue;
      if (d[idx] < 64 && d[idx + 1] < 64 && d[idx + 2] < 64) continue;

      if (waterRows > 0 && y === colY) {
        d[idx] = sparkle ? spkR : surfR;
        d[idx + 1] = sparkle ? spkG : surfG;
        d[idx + 2] = sparkle ? spkB : surfB;
      } else if (waterRows > 0 && y > colY) {
        d[idx] = Math.min(255, Math.max(0, Math.round(r * 0.85 + d[idx] * 0.15)));
        d[idx + 1] = Math.min(255, Math.max(0, Math.round(g * 0.85 + d[idx + 1] * 0.15)));
        d[idx + 2] = Math.min(255, Math.max(0, Math.round(b * 0.85 + d[idx + 2] * 0.15)));
      } else {
        const isInnerRim =
          isDarkOrEmpty(x - 1, y) ||
          isDarkOrEmpty(x + 1, y) ||
          isDarkOrEmpty(x, y - 1) ||
          isDarkOrEmpty(x, y + 1);
        if (isInnerRim) {
          d[idx] = Math.min(255, Math.max(0, Math.round(214 * 0.75 + d[idx] * 0.25)));
          d[idx + 1] = Math.min(255, Math.max(0, Math.round(228 * 0.75 + d[idx + 1] * 0.25)));
          d[idx + 2] = Math.min(255, Math.max(0, Math.round(246 * 0.75 + d[idx + 2] * 0.25)));
          d[idx + 3] = Math.min(230, Math.max(160, Math.round(alpha * 0.85)));
        } else {
          d[idx] = Math.min(255, Math.max(0, Math.round(132 * 0.55 + d[idx] * 0.45)));
          d[idx + 1] = Math.min(255, Math.max(0, Math.round(152 * 0.55 + d[idx + 1] * 0.45)));
          d[idx + 2] = Math.min(255, Math.max(0, Math.round(184 * 0.55 + d[idx + 2] * 0.45)));
          d[idx + 3] = Math.min(120, Math.max(56, Math.round(alpha * 0.38)));
        }
      }
    }
  }
  return out;
}

export function compositeTrayCombo(
  state: TrayStateName,
  baseFrames: BakedTrayFrame[],
  mood: MoodTintLevel,
  fillStyle: FillStyle,
  fillLevel: number,
  fillColor: string,
  displaySize: PreviewDisplaySize
): CompositedPreviewFrame[] {
  if (baseFrames.length === 0) return [];

  const hasWaterWave = fillStyle !== "none" && fillLevel > 0;
  const totalFrames = hasWaterWave ? lcmCapped(baseFrames.length, 4, 12) : baseFrames.length;
  const out: CompositedPreviewFrame[] = [];
  for (let idx = 0; idx < totalFrames; idx++) {
    const bf = baseFrames[idx % baseFrames.length];
    const rawBase =
      displaySize === 16
        ? bf.img16
        : displaySize === 20
          ? scaleNearest(bf.img24, 20)
          : displaySize === 24
            ? bf.img24
            : bf.img32;

    const tinted =
      state === "hot" && mood === "hot" ? cloneRgba(rawBase) : applyMoodTint(rawBase, mood);

    const finalImg = applyTrayFill(tinted, fillStyle, fillLevel, fillColor, hasWaterWave ? idx % 4 : 0);
    const ms = hasWaterWave ? Math.min(bf.ms, 500) : bf.ms;
    out.push({ image: finalImg, ms });
  }

  return out;
}
