// Renders the PulseSprite app icon from the SVG sources in assets/brand/ into every file the
// bundles need: icon.ico (Windows), icon.icns (macOS), 32x32.png / 128x128.png, the Studio
// favicon, and the header logo of the settings window.
//
//   node tools/generators/generate_app_icons.mjs
//
// Three artworks, picked by output size so small icons stay legible:
//   app-icon.svg        48 px and up, the master design
//   app-icon-small.svg  24-32 px, the master's owl cropped to the head and enlarged
//   app-icon-16.svg     16 px, only the master's owl outline plus two eyes
//
// Windows icons fill the canvas. macOS icons follow Apple's grid: the tile is 824/1024 of the
// canvas, centred (the 16 px entry is the exception, it keeps the full pixel-grid artwork).
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..", "..");
const brandDir = path.join(repoRoot, "assets", "brand");
const iconsDir = path.join(repoRoot, "app", "src-tauri", "icons");
const studioPublicDir = path.join(repoRoot, "studio", "public");
const settingsUiDir = path.join(repoRoot, "app", "ui");

// @resvg/resvg-js is a devDependency of studio/, so resolve it from there.
const requireFromStudio = createRequire(path.join(repoRoot, "studio", "package.json"));
const { Resvg } = requireFromStudio("@resvg/resvg-js");

const art = {
  tiny: fs.readFileSync(path.join(brandDir, "app-icon-16.svg"), "utf8"),
  small: fs.readFileSync(path.join(brandDir, "app-icon-small.svg"), "utf8"),
  full: fs.readFileSync(path.join(brandDir, "app-icon.svg"), "utf8")
};

function artFor(size) {
  if (size <= 16) return art.tiny;
  if (size <= 32) return art.small;
  return art.full;
}

// Fraction of the canvas the tile itself occupies in each artwork's viewBox.
const tileFraction = new Map([
  [art.tiny, 16 / 16],
  [art.small, 31 / 32],
  [art.full, 96 / 100]
]);

const MAC_TILE_FRACTION = 824 / 1024;

/** Wraps an artwork so its tile covers `targetFraction` of a square canvas, centred. */
function withTileFraction(svg, targetFraction) {
  const scale = targetFraction / tileFraction.get(svg);
  const inset = ((1 - scale) / 2) * 1000;
  const inner = svg.replace(
    "<svg ",
    `<svg x="${inset}" y="${inset}" width="${scale * 1000}" height="${scale * 1000}" `
  );
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1000">${inner}</svg>`;
}

function renderPng(svg, size) {
  const resvg = new Resvg(svg, { fitTo: { mode: "width", value: size } });
  const png = resvg.render().asPng();
  return Buffer.from(png);
}

function windowsPng(size) {
  return renderPng(artFor(size), size);
}

function macPng(size) {
  const svg = artFor(size);
  return renderPng(size <= 16 ? svg : withTileFraction(svg, MAC_TILE_FRACTION), size);
}

// Windows .ico: every entry stores a PNG (supported since Windows Vista).
function buildIco(sizes) {
  const entries = sizes.map((size) => ({ size, payload: windowsPng(size) }));
  const dirSize = 6 + entries.length * 16;
  const header = Buffer.alloc(dirSize);
  header.writeUInt16LE(0, 0); // reserved
  header.writeUInt16LE(1, 2); // type 1 = icon
  header.writeUInt16LE(entries.length, 4);

  let dataOffset = dirSize;
  entries.forEach((entry, idx) => {
    const off = 6 + idx * 16;
    header[off] = entry.size >= 256 ? 0 : entry.size;
    header[off + 1] = entry.size >= 256 ? 0 : entry.size;
    header.writeUInt16LE(1, off + 4); // colour planes
    header.writeUInt16LE(32, off + 6); // bits per pixel
    header.writeUInt32LE(entry.payload.length, off + 8);
    header.writeUInt32LE(dataOffset, off + 12);
    dataOffset += entry.payload.length;
  });

  return Buffer.concat([header, ...entries.map((e) => e.payload)]);
}

// Apple's icns run-length encoding, applied to one channel: a control byte below 0x80 means
// "the next (n + 1) bytes are literal", 0x80 and above means "repeat the next byte (n - 125) times".
function icnsRle(channel) {
  const out = [];
  let i = 0;
  while (i < channel.length) {
    let run = 1;
    while (i + run < channel.length && run < 130 && channel[i + run] === channel[i]) run++;
    if (run >= 3) {
      out.push(run + 125, channel[i]);
      i += run;
      continue;
    }
    const start = i;
    while (i < channel.length && i - start < 128) {
      const ahead = channel[i];
      if (i + 2 < channel.length && channel[i + 1] === ahead && channel[i + 2] === ahead) break;
      i++;
    }
    out.push(i - start - 1, ...channel.subarray(start, i));
  }
  return out;
}

// The 16 and 32 px slots (ic04 / ic05) are read as "ARGB" data: the four channels, each RLE'd.
function macArgb(size) {
  const svg = artFor(size);
  const source = size <= 16 ? svg : withTileFraction(svg, MAC_TILE_FRACTION);
  const rgba = new Resvg(source, { fitTo: { mode: "width", value: size } }).render().pixels;
  const count = size * size;
  const channels = [0, 1, 2, 3].map(() => new Uint8Array(count));
  for (let p = 0; p < count; p++) {
    const a = rgba[p * 4 + 3];
    // resvg returns premultiplied colour; ARGB icons store straight colour.
    const unpremultiply = (c) => (a === 0 ? 0 : Math.min(255, Math.round((c * 255) / a)));
    channels[0][p] = a;
    channels[1][p] = unpremultiply(rgba[p * 4]);
    channels[2][p] = unpremultiply(rgba[p * 4 + 1]);
    channels[3][p] = unpremultiply(rgba[p * 4 + 2]);
  }
  return Buffer.concat([Buffer.from("ARGB", "ascii"), ...channels.map((c) => Buffer.from(icnsRle(c)))]);
}

const ARGB_TYPES = new Set(["ic04", "ic05"]);

// macOS .icns: big-endian container of image chunks (OSType + total chunk length + data).
function buildIcns(chunkSpecs) {
  const chunks = chunkSpecs.map(([type, size]) => {
    const png = ARGB_TYPES.has(type) ? macArgb(size) : macPng(size);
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

const icoSizes = [16, 24, 32, 48, 64, 128, 256];
const icnsChunks = [
  ["ic04", 16],
  ["ic05", 32],
  ["ic07", 128],
  ["ic08", 256],
  ["ic09", 512],
  ["ic10", 1024], // 512@2x
  ["ic11", 32], // 16@2x
  ["ic12", 64], // 32@2x
  ["ic13", 256], // 128@2x
  ["ic14", 512] // 256@2x
];

fs.mkdirSync(iconsDir, { recursive: true });
fs.mkdirSync(studioPublicDir, { recursive: true });

const png32 = windowsPng(32);
const png128 = windowsPng(128);
const ico = buildIco(icoSizes);
const icns = buildIcns(icnsChunks);

fs.writeFileSync(path.join(iconsDir, "32x32.png"), png32);
fs.writeFileSync(path.join(iconsDir, "128x128.png"), png128);
fs.writeFileSync(path.join(iconsDir, "icon.ico"), ico);
fs.writeFileSync(path.join(iconsDir, "icon.icns"), icns);
fs.writeFileSync(path.join(studioPublicDir, "favicon.svg"), art.small);
fs.writeFileSync(path.join(settingsUiDir, "app-icon.svg"), art.small);

console.log(
  JSON.stringify({
    iconsDir,
    png32Bytes: png32.length,
    png128Bytes: png128.length,
    icoBytes: ico.length,
    icoEntries: icoSizes.length,
    icnsBytes: icns.length,
    icnsEntries: icnsChunks.length
  })
);
