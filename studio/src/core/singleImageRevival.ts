import {
  applyMoodTint,
  cloneRgba,
  createRgba,
  getPixel,
  scaleNearest,
  setPixel
} from "./builtinProps.ts";
import type { BakedTrayFrame, BakedTrayStates, RgbaBuffer } from "./types.ts";

export type BgRemovalMode = "floodfill" | "badge_circle" | "badge_rounded" | "none";
export type ScalingMode = "auto" | "nearest" | "smooth";

export interface RevivalOptions {
  bgMode: BgRemovalMode;
  tolerance: number;
  addOutline: boolean;
  scalingMode: ScalingMode;
}

export interface RevivalResult {
  base16: RgbaBuffer;
  trimmedPreview: RgbaBuffer;
  opaqueRatio: number;
  edgeContrast: number;
  warning: string | null;
}

export const DEFAULT_REVIVAL_OPTIONS: RevivalOptions = {
  bgMode: "floodfill",
  tolerance: 34,
  addOutline: true,
  scalingMode: "auto"
};

function removeBgFloodfill(src: RgbaBuffer, tolerance: number): RgbaBuffer {
  const out = cloneRgba(src);
  const w = src.width;
  const h = src.height;
  const visited = new Uint8Array(w * h);
  const queue = new Int32Array(w * h);
  let head = 0;
  let tail = 0;

  // Collect average corner/border color or per-seed comparison
  const borderPixels: Array<[number, number]> = [];
  for (let x = 0; x < w; x++) {
    borderPixels.push([x, 0]);
    if (h > 1) borderPixels.push([x, h - 1]);
  }
  for (let y = 1; y < h - 1; y++) {
    borderPixels.push([0, y]);
    if (w > 1) borderPixels.push([w - 1, y]);
  }

  // Dominant corner reference color (ignore transparent corners so transparent PNG outlines stay intact)
  const c0 = getPixel(src, 0, 0);
  const c1 = getPixel(src, w - 1, 0);
  const c2 = getPixel(src, 0, h - 1);
  const c3 = getPixel(src, w - 1, h - 1);
  const opaqueCorners = [c0, c1, c2, c3].filter((c) => c[3] >= 24);
  if (opaqueCorners.length === 0) {
    return out;
  }
  const refR = opaqueCorners.reduce((sum, c) => sum + c[0], 0) / opaqueCorners.length;
  const refG = opaqueCorners.reduce((sum, c) => sum + c[1], 0) / opaqueCorners.length;
  const refB = opaqueCorners.reduce((sum, c) => sum + c[2], 0) / opaqueCorners.length;
  const maxDistSq = tolerance * tolerance * 3;

  const isBgLike = (x: number, y: number): boolean => {
    const idx = (y * w + x) * 4;
    if (out.data[idx + 3] < 24) return true;
    const dr = out.data[idx] - refR;
    const dg = out.data[idx + 1] - refG;
    const db = out.data[idx + 2] - refB;
    return dr * dr + dg * dg + db * db <= maxDistSq;
  };

  for (const [bx, by] of borderPixels) {
    const pIdx = by * w + bx;
    if (!visited[pIdx] && isBgLike(bx, by)) {
      visited[pIdx] = 1;
      queue[tail++] = pIdx;
    }
  }

  while (head < tail) {
    const pIdx = queue[head++];
    const x = pIdx % w;
    const y = Math.floor(pIdx / w);
    out.data[pIdx * 4 + 3] = 0;

    const neighbors: Array<[number, number]> = [
      [x - 1, y],
      [x + 1, y],
      [x, y - 1],
      [x, y + 1]
    ];
    for (const [nx, ny] of neighbors) {
      if (nx < 0 || ny < 0 || nx >= w || ny >= h) continue;
      const nIdx = ny * w + nx;
      if (visited[nIdx]) continue;
      if (isBgLike(nx, ny)) {
        visited[nIdx] = 1;
        queue[tail++] = nIdx;
      }
    }
  }

  return out;
}

function clipBadgeSquare(src: RgbaBuffer, mode: "badge_circle" | "badge_rounded"): RgbaBuffer {
  const side = Math.min(src.width, src.height);
  const ox = Math.floor((src.width - side) / 2);
  const oy = Math.floor((src.height - side) / 2);
  const out = createRgba(side, side);
  const half = side / 2;
  const radius = half - 0.25;
  const corner = side * 0.28;

  for (let y = 0; y < side; y++) {
    for (let x = 0; x < side; x++) {
      let inside = true;
      if (mode === "badge_circle") {
        const dx = x + 0.5 - half;
        const dy = y + 0.5 - half;
        inside = dx * dx + dy * dy <= radius * radius;
      } else {
        const cx = Math.max(corner - (x + 0.5), 0, x + 0.5 - (side - corner));
        const cy = Math.max(corner - (y + 0.5), 0, y + 0.5 - (side - corner));
        inside = cx * cx + cy * cy <= corner * corner;
      }
      if (inside) {
        setPixel(out, x, y, getPixel(src, ox + x, oy + y));
      }
    }
  }
  return out;
}

export function cropToUnionBox(frames: RgbaBuffer[]): RgbaBuffer[] {
  if (frames.length === 0) return [];
  let minX = frames[0].width;
  let maxX = -1;
  let minY = frames[0].height;
  let maxY = -1;
  for (const src of frames) {
    for (let y = 0; y < src.height; y++) {
      for (let x = 0; x < src.width; x++) {
        const idx = (y * src.width + x) * 4;
        if (src.data[idx + 3] >= 128) {
          if (x < minX) minX = x;
          if (x > maxX) maxX = x;
          if (y < minY) minY = y;
          if (y > maxY) maxY = y;
        }
      }
    }
  }
  if (maxX < minX || maxY < minY) {
    return frames.map((f) => cloneRgba(f));
  }
  const cw = maxX - minX + 1;
  const ch = maxY - minY + 1;
  return frames.map((src) => {
    const out = createRgba(cw, ch);
    for (let y = 0; y < ch; y++) {
      for (let x = 0; x < cw; x++) {
        if (minX + x < src.width && minY + y < src.height) {
          setPixel(out, x, y, getPixel(src, minX + x, minY + y));
        }
      }
    }
    return out;
  });
}

function cropTight(src: RgbaBuffer): RgbaBuffer {
  let minX = src.width;
  let maxX = -1;
  let minY = src.height;
  let maxY = -1;
  for (let y = 0; y < src.height; y++) {
    for (let x = 0; x < src.width; x++) {
      const idx = (y * src.width + x) * 4;
      if (src.data[idx + 3] >= 128) {
        if (x < minX) minX = x;
        if (x > maxX) maxX = x;
        if (y < minY) minY = y;
        if (y > maxY) maxY = y;
      }
    }
  }
  if (maxX < minX || maxY < minY) {
    return cloneRgba(src);
  }
  const cw = maxX - minX + 1;
  const ch = maxY - minY + 1;
  const out = createRgba(cw, ch);
  for (let y = 0; y < ch; y++) {
    for (let x = 0; x < cw; x++) {
      setPixel(out, x, y, getPixel(src, minX + x, minY + y));
    }
  }
  return out;
}

function downscaleBoxCrisp(src: RgbaBuffer, dstW: number, dstH: number): RgbaBuffer {
  const out = createRgba(dstW, dstH);
  for (let y = 0; y < dstH; y++) {
    const sy0 = (y * src.height) / dstH;
    const sy1 = ((y + 1) * src.height) / dstH;
    for (let x = 0; x < dstW; x++) {
      const sx0 = (x * src.width) / dstW;
      const sx1 = ((x + 1) * src.width) / dstW;
      let rSum = 0;
      let gSum = 0;
      let bSum = 0;
      let aSum = 0;
      let wSum = 0;
      let covSum = 0;

      const iy0 = Math.floor(sy0);
      const iy1 = Math.min(src.height - 1, Math.floor(Math.max(sy0, sy1 - 1e-6)));
      const ix0 = Math.floor(sx0);
      const ix1 = Math.min(src.width - 1, Math.floor(Math.max(sx0, sx1 - 1e-6)));

      for (let sy = iy0; sy <= iy1; sy++) {
        for (let sx = ix0; sx <= ix1; sx++) {
          const px = getPixel(src, sx, sy);
          const a = px[3] / 255;
          rSum += px[0] * a;
          gSum += px[1] * a;
          bSum += px[2] * a;
          aSum += px[3];
          wSum += a;
          covSum += 1;
        }
      }
      if (covSum > 0) {
        const avgAlpha = aSum / covSum;
        // Hard alpha cleanup avoids muddy semi-transparent edges at 16px
        if (avgAlpha >= 110 && wSum > 0) {
          setPixel(out, x, y, [
            Math.round(rSum / wSum),
            Math.round(gSum / wSum),
            Math.round(bSum / wSum),
            255
          ]);
        }
      }
    }
  }
  return out;
}

function downscaleNearestTo(src: RgbaBuffer, dstW: number, dstH: number): RgbaBuffer {
  const out = createRgba(dstW, dstH);
  for (let y = 0; y < dstH; y++) {
    const sy = Math.min(src.height - 1, Math.floor((y * src.height) / dstH));
    for (let x = 0; x < dstW; x++) {
      const sx = Math.min(src.width - 1, Math.floor((x * src.width) / dstW));
      const px = getPixel(src, sx, sy);
      if (px[3] >= 128) {
        setPixel(out, x, y, [px[0], px[1], px[2], 255]);
      }
    }
  }
  return out;
}

export function normalizeToTraySize(
  trimmed: RgbaBuffer,
  targetPx: number,
  addOutline: boolean,
  scalingMode: ScalingMode
): RgbaBuffer {
  const maxW = addOutline ? Math.max(2, targetPx - 2) : targetPx;
  const maxH = addOutline ? Math.max(2, targetPx - 2) : targetPx;
  const scale = Math.min(maxW / Math.max(1, trimmed.width), maxH / Math.max(1, trimmed.height));
  const fitW = Math.max(1, Math.round(trimmed.width * scale));
  const fitH = Math.max(1, Math.round(trimmed.height * scale));

  const useNearest =
    scalingMode === "nearest" ||
    (scalingMode === "auto" && trimmed.width <= 64 && trimmed.height <= 64);

  const fitted = useNearest
    ? downscaleNearestTo(trimmed, fitW, fitH)
    : downscaleBoxCrisp(trimmed, fitW, fitH);

  const canvas = createRgba(targetPx, targetPx);
  const ox = Math.floor((targetPx - fitW) / 2);
  const oy = Math.floor((targetPx - fitH) / 2);

  for (let y = 0; y < fitH; y++) {
    for (let x = 0; x < fitW; x++) {
      const px = getPixel(fitted, x, y);
      if (px[3] > 0) {
        setPixel(canvas, ox + x, oy + y, px);
      }
    }
  }

  if (!addOutline) {
    return canvas;
  }

  const outlined = cloneRgba(canvas);
  const dark: [number, number, number, number] = [16, 18, 28, 255];
  for (let y = 0; y < targetPx; y++) {
    for (let x = 0; x < targetPx; x++) {
      if (getPixel(canvas, x, y)[3] > 0) continue;
      const hasNeighbor =
        (x > 0 && getPixel(canvas, x - 1, y)[3] > 0) ||
        (x < targetPx - 1 && getPixel(canvas, x + 1, y)[3] > 0) ||
        (y > 0 && getPixel(canvas, x, y - 1)[3] > 0) ||
        (y < targetPx - 1 && getPixel(canvas, x, y + 1)[3] > 0);
      if (hasNeighbor) {
        setPixel(outlined, x, y, dark);
      }
    }
  }
  return outlined;
}

export function normalizeToTray16(
  trimmed: RgbaBuffer,
  addOutline: boolean,
  scalingMode: ScalingMode
): RgbaBuffer {
  return normalizeToTraySize(trimmed, 16, addOutline, scalingMode);
}

export function preprocessSingleImage(src: RgbaBuffer, opts: RevivalOptions): RevivalResult {
  let cleaned: RgbaBuffer;
  if (opts.bgMode === "floodfill") {
    cleaned = removeBgFloodfill(src, opts.tolerance);
  } else if (opts.bgMode === "badge_circle" || opts.bgMode === "badge_rounded") {
    cleaned = clipBadgeSquare(src, opts.bgMode);
  } else {
    cleaned = cloneRgba(src);
  }

  const trimmed = cropTight(cleaned);
  const base16 = normalizeToTray16(trimmed, opts.addOutline, opts.scalingMode);

  let opaqueCount = 0;
  let contrastSum = 0;
  let contrastPairs = 0;
  for (let y = 0; y < 16; y++) {
    for (let x = 0; x < 16; x++) {
      const p = getPixel(base16, x, y);
      if (p[3] > 0) {
        opaqueCount++;
        if (x < 15) {
          const r = getPixel(base16, x + 1, y);
          if (r[3] > 0) {
            contrastSum += (Math.abs(p[0] - r[0]) + Math.abs(p[1] - r[1]) + Math.abs(p[2] - r[2])) / 3;
            contrastPairs++;
          }
        }
      }
    }
  }
  const opaqueRatio = opaqueCount / 256;
  const edgeContrast = contrastPairs > 0 ? contrastSum / contrastPairs : 0;

  let warning: string | null = null;
  if (opaqueRatio < 0.22) {
    warning = "有效轮廓占比偏低（<22%），建议提高抠图容差或切换为“圆角/圆形徽章裁切 + 1px 外描边”。";
  } else if (src.width >= 128 && edgeContrast < 18 && !opts.addOutline) {
    warning = "复杂照片在 16px 下轮廓对比度偏弱，建议开启 1px 外描边或使用徽章裁切模式。";
  }

  return {
    base16,
    trimmedPreview: trimmed,
    opaqueRatio,
    edgeContrast,
    warning
  };
}

// Integer pixel transforms for 16x16 Pixel-Safe Baker (zero sub-pixel blurring)
function shiftWhole(img: RgbaBuffer, dx: number, dy: number): RgbaBuffer {
  const out = createRgba(img.width, img.height);
  for (let y = 0; y < img.height; y++) {
    for (let x = 0; x < img.width; x++) {
      const px = getPixel(img, x, y);
      if (px[3] > 0) {
        setPixel(out, x + dx, y + dy, px);
      }
    }
  }
  return out;
}

function squashUpperHalfDown1Px(img: RgbaBuffer): RgbaBuffer {
  let minY = img.height;
  let maxY = -1;
  for (let y = 0; y < img.height; y++) {
    for (let x = 0; x < img.width; x++) {
      if (getPixel(img, x, y)[3] > 0) {
        if (y < minY) minY = y;
        if (y > maxY) maxY = y;
      }
    }
  }
  if (maxY - minY < 4) return cloneRgba(img);

  const midY = Math.floor((minY + maxY) / 2);
  const out = createRgba(img.width, img.height);
  // Keep bottom half anchored so feet stay locked on bottom row
  for (let y = midY; y <= maxY; y++) {
    for (let x = 0; x < img.width; x++) {
      const px = getPixel(img, x, y);
      if (px[3] > 0) setPixel(out, x, y, px);
    }
  }
  // Drop upper half down by 1 integer pixel
  for (let y = minY; y < midY; y++) {
    for (let x = 0; x < img.width; x++) {
      const px = getPixel(img, x, y);
      if (px[3] > 0) {
        setPixel(out, x, Math.min(img.height - 1, y + 1), px);
      }
    }
  }
  return out;
}

function skewUpperRight(img: RgbaBuffer, topShift: number): RgbaBuffer {
  let minY = img.height;
  let maxY = -1;
  for (let y = 0; y < img.height; y++) {
    for (let x = 0; x < img.width; x++) {
      if (getPixel(img, x, y)[3] > 0) {
        if (y < minY) minY = y;
        if (y > maxY) maxY = y;
      }
    }
  }
  if (maxY <= minY) return cloneRgba(img);
  const span = maxY - minY;
  const out = createRgba(img.width, img.height);
  for (let y = minY; y <= maxY; y++) {
    const t = (maxY - y) / span; // 0 at bottom foot, 1 at top head
    const dx = Math.round(t * topShift);
    for (let x = 0; x < img.width; x++) {
      const px = getPixel(img, x, y);
      if (px[3] > 0) {
        setPixel(out, Math.min(img.width - 1, Math.max(0, x + dx)), y, px);
      }
    }
  }
  return out;
}

export function makeMultiSizeFrame(img16: RgbaBuffer, ms: number): BakedTrayFrame {
  return {
    ms,
    img16: cloneRgba(img16),
    img24: scaleNearest(img16, 24),
    img32: scaleNearest(img16, 32)
  };
}

export function bakePixelSafeTrayStates(base16: RgbaBuffer): BakedTrayStates {
  const fOrig = cloneRgba(base16);
  const fSquash = squashUpperHalfDown1Px(base16);
  const fUp = shiftWhole(base16, 0, -1);
  const fRight = shiftWhole(base16, 1, 0);
  const fLeft = shiftWhole(base16, -1, 0);
  const fHotBase = applyMoodTint(base16, "hot");
  const fHotJitter = shiftWhole(fHotBase, 1, 0);
  const fFan1 = skewUpperRight(base16, 1);
  const fFan2 = skewUpperRight(base16, 2);

  return {
    calm: [makeMultiSizeFrame(fOrig, 550), makeMultiSizeFrame(fSquash, 450)],
    active: [
      makeMultiSizeFrame(fOrig, 450),
      makeMultiSizeFrame(fUp, 450),
      makeMultiSizeFrame(fRight, 450),
      makeMultiSizeFrame(fSquash, 450)
    ],
    intense: [
      makeMultiSizeFrame(fLeft, 250),
      makeMultiSizeFrame(fRight, 250),
      makeMultiSizeFrame(fUp, 250),
      makeMultiSizeFrame(fRight, 250)
    ],
    hot: [makeMultiSizeFrame(fHotBase, 350), makeMultiSizeFrame(fHotJitter, 350)],
    fan: [makeMultiSizeFrame(fFan1, 300), makeMultiSizeFrame(fFan2, 300)]
  };
}
