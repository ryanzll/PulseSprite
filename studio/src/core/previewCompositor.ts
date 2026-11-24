import {
  applyMoodTint,
  blendSourceOver,
  cloneRgba,
  padCentered,
  renderBuiltinPropFrames
} from "./builtinProps.ts";
import type { BakedTrayFrame, MoodTintLevel, RgbaBuffer, TrayStateName } from "./types.ts";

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

function normalizeBuiltinPropId(propId: string): string {
  if (!propId || propId === "none" || propId === "builtin:none") return "builtin:none";
  if (propId.startsWith("builtin:")) return propId;
  switch (propId) {
    case "mem":
    case "mem_bar":
      return "builtin:mem_bar";
    case "fan":
    case "windmill":
      return "builtin:windmill";
    case "temp":
    case "thermometer":
      return "builtin:thermometer";
    case "battery":
      return "builtin:battery";
    case "bolt":
      return "builtin:bolt";
    case "disk":
      return "builtin:disk";
    case "alert":
      return "builtin:alert";
    default:
      return propId;
  }
}

export function compositeTrayCombo(
  state: TrayStateName,
  baseFrames: BakedTrayFrame[],
  mood: MoodTintLevel,
  propId: string,
  displaySize: PreviewDisplaySize
): CompositedPreviewFrame[] {
  if (baseFrames.length === 0) return [];

  const srcSize = displaySize === 20 ? 16 : displaySize;
  const canonicalProp = normalizeBuiltinPropId(propId);
  const propFrames = renderBuiltinPropFrames(canonicalProp, srcSize);
  const totalFrames =
    propFrames.length === 0 ? baseFrames.length : lcmCapped(baseFrames.length, propFrames.length, 8);

  const out: CompositedPreviewFrame[] = [];
  for (let idx = 0; idx < totalFrames; idx++) {
    const bf = baseFrames[idx % baseFrames.length];
    const rawBase = srcSize === 16 ? bf.img16 : srcSize === 24 ? bf.img24 : bf.img32;

    const tinted =
      state === "hot" && mood === "hot" ? cloneRgba(rawBase) : applyMoodTint(rawBase, mood);

    const composited =
      propFrames.length === 0
        ? tinted
        : blendSourceOver(tinted, propFrames[idx % propFrames.length]);

    const finalImg = displaySize === 20 ? padCentered(composited, 20) : composited;
    const ms =
      propFrames.length > 1 && baseFrames.length > 1 ? Math.min(bf.ms, 500) : bf.ms;

    out.push({ image: finalImg, ms });
  }

  return out;
}
