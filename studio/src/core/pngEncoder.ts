import type { RgbaBuffer } from "./types.ts";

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

export function crc32(bytes: Uint8Array): number {
  let c = 0xffffffff;
  for (let i = 0; i < bytes.length; i++) {
    c = CRC_TABLE[(c ^ bytes[i]) & 0xff] ^ (c >>> 8);
  }
  return (c ^ 0xffffffff) >>> 0;
}

function adler32(bytes: Uint8Array): number {
  let a = 1;
  let b = 0;
  for (let i = 0; i < bytes.length; i++) {
    a = (a + bytes[i]) % 65521;
    b = (b + a) % 65521;
  }
  return ((b << 16) | a) >>> 0;
}

function writeU32BE(buf: Uint8Array, off: number, val: number): void {
  buf[off] = (val >>> 24) & 0xff;
  buf[off + 1] = (val >>> 16) & 0xff;
  buf[off + 2] = (val >>> 8) & 0xff;
  buf[off + 3] = val & 0xff;
}

function makeChunk(type: string, payload: Uint8Array): Uint8Array {
  const out = new Uint8Array(12 + payload.length);
  writeU32BE(out, 0, payload.length);
  for (let i = 0; i < 4; i++) out[4 + i] = type.charCodeAt(i);
  out.set(payload, 8);
  writeU32BE(out, 8 + payload.length, crc32(out.subarray(4, 8 + payload.length)));
  return out;
}

function wrapZlibUncompressed(raw: Uint8Array): Uint8Array {
  // Stored zlib blocks (max 65535 bytes per block)
  const blockCount = Math.max(1, Math.ceil(raw.length / 65535));
  const out = new Uint8Array(2 + raw.length + blockCount * 5 + 4);
  let pos = 0;
  out[pos++] = 0x78; // CMF: deflate, 32K window
  out[pos++] = 0x01; // FLG: no dict, check bits

  let offset = 0;
  for (let b = 0; b < blockCount; b++) {
    const chunkLen = Math.min(65535, raw.length - offset);
    const isLast = b === blockCount - 1 ? 1 : 0;
    out[pos++] = isLast;
    out[pos++] = chunkLen & 0xff;
    out[pos++] = (chunkLen >>> 8) & 0xff;
    const nlen = (~chunkLen) & 0xffff;
    out[pos++] = nlen & 0xff;
    out[pos++] = (nlen >>> 8) & 0xff;
    out.set(raw.subarray(offset, offset + chunkLen), pos);
    pos += chunkLen;
    offset += chunkLen;
  }

  writeU32BE(out, pos, adler32(raw));
  return out;
}

export function encodeRgbaPng(img: RgbaBuffer): Uint8Array {
  const rowBytes = img.width * 4 + 1;
  const rawScanlines = new Uint8Array(rowBytes * img.height);
  for (let y = 0; y < img.height; y++) {
    const rowStart = y * rowBytes;
    rawScanlines[rowStart] = 0; // filter None
    const srcStart = y * img.width * 4;
    rawScanlines.set(img.data.subarray(srcStart, srcStart + img.width * 4), rowStart + 1);
  }

  const ihdr = new Uint8Array(13);
  writeU32BE(ihdr, 0, img.width);
  writeU32BE(ihdr, 4, img.height);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const sig = new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]);
  const cIhdr = makeChunk("IHDR", ihdr);
  const cIdat = makeChunk("IDAT", wrapZlibUncompressed(rawScanlines));
  const cIend = makeChunk("IEND", new Uint8Array(0));

  const png = new Uint8Array(sig.length + cIhdr.length + cIdat.length + cIend.length);
  let p = 0;
  for (const part of [sig, cIhdr, cIdat, cIend]) {
    png.set(part, p);
    p += part.length;
  }
  return png;
}
