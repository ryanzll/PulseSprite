import { cloneRgba, createRgba, getPixel, setPixel } from "./builtinProps.ts";
import { normalizeToTray16 } from "./singleImageRevival.ts";
import type { RgbaBuffer } from "./types.ts";

export interface DecodedFrame {
  image: RgbaBuffer;
  ms: number;
}

function readU16(bytes: Uint8Array, off: number): number {
  return bytes[off] | (bytes[off + 1] << 8);
}

function lzwDecode(minCodeSize: number, data: Uint8Array, pixelCount: number): Uint8Array {
  const clearCode = 1 << minCodeSize;
  const eoiCode = clearCode + 1;
  let codeSize = minCodeSize + 1;
  let nextCode = eoiCode + 1;
  let codeMask = (1 << codeSize) - 1;

  const prefix = new Int32Array(4096);
  const suffix = new Uint8Array(4096);
  const stack = new Uint8Array(4096);
  const out = new Uint8Array(pixelCount);

  const resetTable = () => {
    codeSize = minCodeSize + 1;
    nextCode = eoiCode + 1;
    codeMask = (1 << codeSize) - 1;
    for (let i = 0; i < clearCode; i++) {
      prefix[i] = -1;
      suffix[i] = i;
    }
  };

  resetTable();

  let bitBuf = 0;
  let bitCount = 0;
  let bytePos = 0;
  let outPos = 0;
  let prevCode = -1;
  let firstChar = 0;

  while (outPos < pixelCount) {
    while (bitCount < codeSize && bytePos < data.length) {
      bitBuf |= data[bytePos++] << bitCount;
      bitCount += 8;
    }
    if (bitCount < codeSize) break;
    const code = bitBuf & codeMask;
    bitBuf >>= codeSize;
    bitCount -= codeSize;

    if (code === clearCode) {
      resetTable();
      prevCode = -1;
      continue;
    }
    if (code === eoiCode) break;

    let inCode = code;
    let stackTop = 0;
    if (code >= nextCode) {
      if (prevCode < 0) break;
      stack[stackTop++] = firstChar;
      inCode = prevCode;
    }
    while (inCode >= clearCode) {
      stack[stackTop++] = suffix[inCode];
      inCode = prefix[inCode];
      if (stackTop >= 4095) break;
    }
    firstChar = suffix[inCode];
    stack[stackTop++] = firstChar;

    while (stackTop > 0 && outPos < pixelCount) {
      out[outPos++] = stack[--stackTop];
    }

    if (prevCode >= 0 && nextCode < 4096) {
      prefix[nextCode] = prevCode;
      suffix[nextCode] = firstChar;
      nextCode++;
      if (nextCode > codeMask && codeSize < 12) {
        codeSize++;
        codeMask = (1 << codeSize) - 1;
      }
    }
    prevCode = code;
  }

  return out;
}

export function decodeGif(bytes: Uint8Array): DecodedFrame[] {
  if (bytes.length < 13) throw new Error("GIF file too short");
  const sig = String.fromCharCode(...bytes.slice(0, 6));
  if (sig !== "GIF87a" && sig !== "GIF89a") {
    throw new Error(`Unsupported GIF signature: ${sig}`);
  }

  const width = readU16(bytes, 6);
  const height = readU16(bytes, 8);
  const packed = bytes[10];
  const hasGct = (packed & 0x80) !== 0;
  const gctSize = hasGct ? 3 * (1 << ((packed & 0x07) + 1)) : 0;

  let pos = 13;
  const gct = hasGct ? bytes.slice(pos, pos + gctSize) : new Uint8Array(0);
  pos += gctSize;

  let canvas = createRgba(width, height);
  let delayMs = 150;
  let disposal = 0;
  let transIndex = -1;
  const frames: DecodedFrame[] = [];

  const readSubBlocks = (): Uint8Array => {
    const parts: Uint8Array[] = [];
    let total = 0;
    while (pos < bytes.length) {
      const len = bytes[pos++];
      if (len === 0) break;
      const chunk = bytes.slice(pos, pos + len);
      pos += len;
      parts.push(chunk);
      total += chunk.length;
    }
    const merged = new Uint8Array(total);
    let off = 0;
    for (const p of parts) {
      merged.set(p, off);
      off += p.length;
    }
    return merged;
  };

  while (pos < bytes.length) {
    const marker = bytes[pos++];
    if (marker === 0x3b) break; // Trailer

    if (marker === 0x21) {
      const label = bytes[pos++];
      if (label === 0xf9 && pos + 6 < bytes.length) {
        const blkSize = bytes[pos++];
        const gcePacked = bytes[pos];
        disposal = (gcePacked >> 2) & 0x07;
        const hasTrans = (gcePacked & 0x01) !== 0;
        delayMs = Math.max(80, readU16(bytes, pos + 1) * 10);
        transIndex = hasTrans ? bytes[pos + 3] : -1;
        pos += blkSize;
        if (bytes[pos] === 0) pos++;
      } else {
        readSubBlocks();
      }
    } else if (marker === 0x2c) {
      const left = readU16(bytes, pos);
      const top = readU16(bytes, pos + 2);
      const fw = readU16(bytes, pos + 4);
      const fh = readU16(bytes, pos + 6);
      const fPacked = bytes[pos + 8];
      pos += 9;

      const hasLct = (fPacked & 0x80) !== 0;
      const interlaced = (fPacked & 0x40) !== 0;
      const lctSize = hasLct ? 3 * (1 << ((fPacked & 0x07) + 1)) : 0;
      const colorTable = hasLct ? bytes.slice(pos, pos + lctSize) : gct;
      pos += lctSize;

      const minCodeSize = bytes[pos++];
      const lzwBytes = readSubBlocks();
      const indices = lzwDecode(minCodeSize, lzwBytes, fw * fh);
      const prevCanvas = disposal === 3 ? cloneRgba(canvas) : null;

      const rowOrder: number[] = [];
      if (!interlaced) {
        for (let y = 0; y < fh; y++) rowOrder.push(y);
      } else {
        for (const [start, step] of [
          [0, 8],
          [4, 8],
          [2, 4],
          [1, 2]
        ]) {
          for (let y = start; y < fh; y += step) rowOrder.push(y);
        }
      }

      for (let ry = 0; ry < fh; ry++) {
        const y = rowOrder[ry];
        for (let x = 0; x < fw; x++) {
          const cIdx = indices[ry * fw + x];
          if (cIdx === transIndex) continue;
          const tOff = cIdx * 3;
          if (tOff + 2 < colorTable.length) {
            setPixel(canvas, left + x, top + y, [
              colorTable[tOff],
              colorTable[tOff + 1],
              colorTable[tOff + 2],
              255
            ]);
          }
        }
      }

      frames.push({ image: cloneRgba(canvas), ms: delayMs });

      if (disposal === 2) {
        for (let y = top; y < top + fh; y++) {
          for (let x = left; x < left + fw; x++) {
            setPixel(canvas, x, y, [0, 0, 0, 0]);
          }
        }
      } else if (disposal === 3 && prevCanvas) {
        canvas = prevCanvas;
      }

      delayMs = 150;
      disposal = 0;
      transIndex = -1;
    } else {
      break;
    }
  }

  return frames;
}

export interface RawApngFrameBlob {
  pngBytes: Uint8Array;
  ms: number;
  xOffset: number;
  yOffset: number;
  width: number;
  height: number;
  disposeOp: number;
  blendOp: number;
}

function readU32BE(bytes: Uint8Array, off: number): number {
  return (
    ((bytes[off] << 24) | (bytes[off + 1] << 16) | (bytes[off + 2] << 8) | bytes[off + 3]) >>> 0
  );
}

function writeU32BE(out: Uint8Array, off: number, val: number): void {
  out[off] = (val >>> 24) & 0xff;
  out[off + 1] = (val >>> 16) & 0xff;
  out[off + 2] = (val >>> 8) & 0xff;
  out[off + 3] = val & 0xff;
}

const CRC_TABLE = (() => {
  const t = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) {
      c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    }
    t[n] = c >>> 0;
  }
  return t;
})();

function crc32(bytes: Uint8Array): number {
  let c = 0xffffffff;
  for (let i = 0; i < bytes.length; i++) {
    c = CRC_TABLE[(c ^ bytes[i]) & 0xff] ^ (c >>> 8);
  }
  return (c ^ 0xffffffff) >>> 0;
}

function makePngChunk(type: string, data: Uint8Array): Uint8Array {
  const out = new Uint8Array(12 + data.length);
  writeU32BE(out, 0, data.length);
  for (let i = 0; i < 4; i++) out[4 + i] = type.charCodeAt(i);
  out.set(data, 8);
  const crc = crc32(out.subarray(4, 8 + data.length));
  writeU32BE(out, 8 + data.length, crc);
  return out;
}

export function extractApngFrames(bytes: Uint8Array): {
  canvasWidth: number;
  canvasHeight: number;
  frames: RawApngFrameBlob[];
} {
  const pngSig = [137, 80, 78, 71, 13, 10, 26, 10];
  for (let i = 0; i < 8; i++) {
    if (bytes[i] !== pngSig[i]) throw new Error("Not a valid PNG/APNG file");
  }

  let ihdrData = new Uint8Array(0);
  const ancillary: Uint8Array[] = [];
  let pos = 8;
  let canvasWidth = 0;
  let canvasHeight = 0;

  interface PendingFrame {
    ms: number;
    xOffset: number;
    yOffset: number;
    width: number;
    height: number;
    disposeOp: number;
    blendOp: number;
    idatChunks: Uint8Array[];
  }

  const frames: PendingFrame[] = [];
  let current: PendingFrame | null = null;
  let defaultIdat: Uint8Array[] = [];

  while (pos + 12 <= bytes.length) {
    const len = readU32BE(bytes, pos);
    const type = String.fromCharCode(bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]);
    const data = bytes.slice(pos + 8, pos + 8 + len);
    pos += 12 + len;

    if (type === "IHDR") {
      ihdrData = data;
      canvasWidth = readU32BE(data, 0);
      canvasHeight = readU32BE(data, 4);
    } else if (type === "PLTE" || type === "tRNS") {
      ancillary.push(makePngChunk(type, data));
    } else if (type === "fcTL") {
      const fw = readU32BE(data, 4);
      const fh = readU32BE(data, 8);
      const xOffset = readU32BE(data, 12);
      const yOffset = readU32BE(data, 16);
      const delayNum = (data[20] << 8) | data[21];
      const delayDen = ((data[22] << 8) | data[23]) || 100;
      const ms = Math.max(80, Math.round((delayNum / delayDen) * 1000));
      current = {
        ms,
        xOffset,
        yOffset,
        width: fw,
        height: fh,
        disposeOp: data[24],
        blendOp: data[25],
        idatChunks: []
      };
      frames.push(current);
    } else if (type === "IDAT") {
      if (current) current.idatChunks.push(data);
      else defaultIdat.push(data);
    } else if (type === "fdAT" && current && data.length > 4) {
      current.idatChunks.push(data.slice(4));
    } else if (type === "IEND") {
      break;
    }
  }

  if (frames.length === 0) {
    frames.push({
      ms: 500,
      xOffset: 0,
      yOffset: 0,
      width: canvasWidth,
      height: canvasHeight,
      disposeOp: 0,
      blendOp: 0,
      idatChunks: defaultIdat
    });
  }

  const iend = makePngChunk("IEND", new Uint8Array(0));
  const outFrames: RawApngFrameBlob[] = frames
    .filter((f) => f.idatChunks.length > 0)
    .map((f) => {
      const fIhdr = new Uint8Array(ihdrData);
      writeU32BE(fIhdr, 0, f.width);
      writeU32BE(fIhdr, 4, f.height);
      const parts: Uint8Array[] = [new Uint8Array(pngSig), makePngChunk("IHDR", fIhdr), ...ancillary];
      for (const id of f.idatChunks) parts.push(makePngChunk("IDAT", id));
      parts.push(iend);
      const total = parts.reduce((a, b) => a + b.length, 0);
      const merged = new Uint8Array(total);
      let off = 0;
      for (const p of parts) {
        merged.set(p, off);
        off += p.length;
      }
      return {
        pngBytes: merged,
        ms: f.ms,
        xOffset: f.xOffset,
        yOffset: f.yOffset,
        width: f.width,
        height: f.height,
        disposeOp: f.disposeOp,
        blendOp: f.blendOp
      };
    });

  return { canvasWidth, canvasHeight, frames: outFrames };
}

export function sliceSpriteSheet(
  src: RgbaBuffer,
  cols: number,
  rows: number,
  defaultMs: number
): DecodedFrame[] {
  const safeCols = Math.max(1, Math.floor(cols));
  const safeRows = Math.max(1, Math.floor(rows));
  const cellW = Math.max(1, Math.floor(src.width / safeCols));
  const cellH = Math.max(1, Math.floor(src.height / safeRows));
  const frames: DecodedFrame[] = [];

  for (let r = 0; r < safeRows; r++) {
    for (let c = 0; c < safeCols; c++) {
      const cell = createRgba(cellW, cellH);
      let opaque = 0;
      for (let y = 0; y < cellH; y++) {
        for (let x = 0; x < cellW; x++) {
          const px = getPixel(src, c * cellW + x, r * cellH + y);
          if (px[3] > 20) opaque++;
          setPixel(cell, x, y, px);
        }
      }
      if (opaque > 0) {
        frames.push({ image: cell, ms: Math.max(120, defaultMs) });
      }
    }
  }
  return frames;
}

export function inspectSpriteSheetCells(
  src: RgbaBuffer,
  cols: number,
  rows: number
): { cellW: number; cellH: number; nonEmpty: boolean[] } {
  const safeCols = Math.max(1, Math.floor(cols));
  const safeRows = Math.max(1, Math.floor(rows));
  const cellW = Math.max(1, Math.floor(src.width / safeCols));
  const cellH = Math.max(1, Math.floor(src.height / safeRows));
  const nonEmpty: boolean[] = [];

  for (let r = 0; r < safeRows; r++) {
    for (let c = 0; c < safeCols; c++) {
      let hasPixel = false;
      for (let y = 0; y < cellH && !hasPixel; y++) {
        for (let x = 0; x < cellW; x++) {
          const px = getPixel(src, c * cellW + x, r * cellH + y);
          if (px[3] > 20) {
            hasPixel = true;
            break;
          }
        }
      }
      nonEmpty.push(hasPixel);
    }
  }
  return { cellW, cellH, nonEmpty };
}

export function sliceSpriteSheetCells(
  src: RgbaBuffer,
  cols: number,
  rows: number,
  selectedIndices: number[],
  defaultMs: number,
  cropUnion = true
): DecodedFrame[] {
  const safeCols = Math.max(1, Math.floor(cols));
  const safeRows = Math.max(1, Math.floor(rows));
  const totalCells = safeCols * safeRows;
  const cellW = Math.max(1, Math.floor(src.width / safeCols));
  const cellH = Math.max(1, Math.floor(src.height / safeRows));
  const ms = Math.max(80, Math.round(defaultMs));

  const rawCells: RgbaBuffer[] = [];
  for (const idx of selectedIndices) {
    if (!Number.isInteger(idx) || idx < 0 || idx >= totalCells) continue;
    const r = Math.floor(idx / safeCols);
    const c = idx % safeCols;
    const cell = createRgba(cellW, cellH);
    for (let y = 0; y < cellH; y++) {
      for (let x = 0; x < cellW; x++) {
        setPixel(cell, x, y, getPixel(src, c * cellW + x, r * cellH + y));
      }
    }
    rawCells.push(cell);
  }

  if (rawCells.length === 0) return [];
  const finalImgs = cropUnion ? cropTightUnion(rawCells) : rawCells;
  return finalImgs.map((image) => ({ image, ms }));
}

export function cropTightUnion(frames: RgbaBuffer[]): RgbaBuffer[] {
  if (frames.length === 0) return [];
  let minX = Number.POSITIVE_INFINITY;
  let maxX = -1;
  let minY = Number.POSITIVE_INFINITY;
  let maxY = -1;

  for (const frame of frames) {
    for (let y = 0; y < frame.height; y++) {
      for (let x = 0; x < frame.width; x++) {
        const idx = (y * frame.width + x) * 4;
        if (frame.data[idx + 3] >= 128) {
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
  return frames.map((frame) => {
    const out = createRgba(cw, ch);
    for (let y = 0; y < ch; y++) {
      const sy = minY + y;
      if (sy < 0 || sy >= frame.height) continue;
      for (let x = 0; x < cw; x++) {
        const sx = minX + x;
        if (sx < 0 || sx >= frame.width) continue;
        setPixel(out, x, y, getPixel(frame, sx, sy));
      }
    }
    return out;
  });
}

export function decimateFrames(
  frames: DecodedFrame[],
  maxFrames: number,
  addOutline: boolean
): DecodedFrame[] {
  if (frames.length === 0) return [];
  const cap = Math.min(4, Math.max(2, maxFrames));
  let selected: DecodedFrame[];

  if (frames.length <= cap) {
    selected = frames.map((f) => ({ image: f.image, ms: Math.max(180, f.ms) }));
  } else {
    selected = [];
    const totalMs = frames.reduce((a, b) => a + b.ms, 0);
    const step = frames.length / cap;
    for (let i = 0; i < cap; i++) {
      const idx = Math.min(frames.length - 1, Math.floor(i * step));
      selected.push({
        image: frames[idx].image,
        ms: Math.max(250, Math.round(totalMs / cap))
      });
    }
  }

  const cropped = cropTightUnion(selected.map((f) => f.image));
  return selected.map((f, idx) => ({
    image: normalizeToTray16(cropped[idx], addOutline, "auto"),
    ms: f.ms
  }));
}
