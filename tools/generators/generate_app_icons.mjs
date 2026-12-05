import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { getLv0StarterTemplates, scaleNearest } from "../../studio/src/core/builtinProps.ts";
import { encodeRgbaPng } from "../../studio/src/core/pngEncoder.ts";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..", "..");
const iconsDir = path.join(repoRoot, "app", "src-tauri", "icons");

function buildBmpIconPayload(rgbaImg) {
  const size = rgbaImg.width;
  const headerSize = 40;
  const xorSize = size * size * 4;
  const andStride = Math.ceil(size / 32) * 4;
  const andSize = andStride * size;
  const buf = Buffer.alloc(headerSize + xorSize + andSize);

  // BITMAPINFOHEADER (40 bytes)
  buf.writeUInt32LE(headerSize, 0);
  buf.writeInt32LE(size, 4);
  buf.writeInt32LE(size * 2, 8); // XOR + AND masks stacked
  buf.writeUInt16LE(1, 12); // biPlanes
  buf.writeUInt16LE(32, 14); // biBitCount
  buf.writeUInt32LE(0, 16); // BI_RGB
  buf.writeUInt32LE(xorSize + andSize, 20);

  // XOR mask: bottom-up BGRA
  let pos = headerSize;
  for (let y = size - 1; y >= 0; y--) {
    for (let x = 0; x < size; x++) {
      const idx = (y * size + x) * 4;
      buf[pos++] = rgbaImg.data[idx + 2]; // B
      buf[pos++] = rgbaImg.data[idx + 1]; // G
      buf[pos++] = rgbaImg.data[idx]; // R
      buf[pos++] = rgbaImg.data[idx + 3]; // A
    }
  }

  // AND mask: bottom-up 1-bit transparency (1 = transparent, 0 = opaque)
  const andStart = headerSize + xorSize;
  for (let rowIdx = 0; rowIdx < size; rowIdx++) {
    const srcY = size - 1 - rowIdx;
    const rowBase = andStart + rowIdx * andStride;
    for (let x = 0; x < size; x++) {
      const alpha = rgbaImg.data[(srcY * size + x) * 4 + 3];
      if (alpha < 128) {
        buf[rowBase + Math.floor(x / 8)] |= 1 << (7 - (x % 8));
      }
    }
  }

  return buf;
}

function buildMultiSizeIco(base16) {
  const sizes = [16, 24, 32, 48, 64, 128, 256];
  const entries = sizes.map((size) => {
    const scaled = scaleNearest(base16, size);
    const payload =
      size === 256 ? Buffer.from(encodeRgbaPng(scaled)) : buildBmpIconPayload(scaled);
    return { size, payload };
  });

  const dirSize = 6 + entries.length * 16;
  const totalSize = dirSize + entries.reduce((sum, e) => sum + e.payload.length, 0);
  const ico = Buffer.alloc(totalSize);

  // ICONDIR
  ico.writeUInt16LE(0, 0); // reserved
  ico.writeUInt16LE(1, 2); // type 1 = icon
  ico.writeUInt16LE(entries.length, 4);

  let dataOffset = dirSize;
  entries.forEach((entry, idx) => {
    const off = 6 + idx * 16;
    ico[off] = entry.size === 256 ? 0 : entry.size;
    ico[off + 1] = entry.size === 256 ? 0 : entry.size;
    ico[off + 2] = 0;
    ico[off + 3] = 0;
    ico.writeUInt16LE(1, off + 4);
    ico.writeUInt16LE(32, off + 6);
    ico.writeUInt32LE(entry.payload.length, off + 8);
    ico.writeUInt32LE(dataOffset, off + 12);

    entry.payload.copy(ico, dataOffset);
    dataOffset += entry.payload.length;
  });

  return ico;
}

// macOS .icns: big-endian container of PNG chunks (OSType + total chunk length + PNG bytes).
function buildIcns(base16) {
  const chunks = [
    ["icp4", 16],
    ["icp5", 32],
    ["icp6", 64],
    ["ic07", 128],
    ["ic08", 256],
    ["ic09", 512]
  ].map(([type, size]) => {
    const png = Buffer.from(encodeRgbaPng(scaleNearest(base16, size)));
    const head = Buffer.alloc(8);
    head.write(type, 0, "ascii");
    head.writeUInt32BE(png.length + 8, 4);
    return Buffer.concat([head, png]);
  });
  const total = 8 + chunks.reduce((sum, c) => sum + c.length, 0);
  const head = Buffer.alloc(8);
  head.write("icns", 0, "ascii");
  head.writeUInt32BE(total, 4);
  return Buffer.concat([head, ...chunks]);
}

const waterDrop = getLv0StarterTemplates().find((t) => t.id === "water_drop");
if (!waterDrop) {
  throw new Error("water_drop template not found");
}

fs.mkdirSync(iconsDir, { recursive: true });

const png32 = encodeRgbaPng(scaleNearest(waterDrop.base16, 32));
const png128 = encodeRgbaPng(scaleNearest(waterDrop.base16, 128));
const icoBytes = buildMultiSizeIco(waterDrop.base16);

fs.writeFileSync(path.join(iconsDir, "32x32.png"), png32);
fs.writeFileSync(path.join(iconsDir, "128x128.png"), png128);
fs.writeFileSync(path.join(iconsDir, "icon.ico"), icoBytes);
fs.writeFileSync(path.join(iconsDir, "icon.icns"), buildIcns(waterDrop.base16));

console.log(
  JSON.stringify({
    iconsDir,
    png32Bytes: png32.length,
    png128Bytes: png128.length,
    icoBytes: icoBytes.length,
    icoEntries: icoBytes.readUInt16LE(4)
  })
);
