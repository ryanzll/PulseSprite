import type { MoodTintLevel, PropDriver, RgbaBuffer } from "./types.ts";

export interface BuiltinPropInfo {
  id: string;
  label: string;
  defaultDriver: PropDriver;
}

export const BUILTIN_PROP_CATALOG: BuiltinPropInfo[] = [
  { id: "builtin:none", label: "无道具", defaultDriver: "none" },
  { id: "builtin:mem_bar", label: "内存条 (RAM)", defaultDriver: "level" },
  { id: "builtin:windmill", label: "旋转风车", defaultDriver: "rate" },
  { id: "builtin:thermometer", label: "温度计", defaultDriver: "level" },
  { id: "builtin:battery", label: "电池格", defaultDriver: "level" },
  { id: "builtin:bolt", label: "高压闪电", defaultDriver: "rate" },
  { id: "builtin:disk", label: "磁盘读写灯", defaultDriver: "rate" },
  { id: "builtin:alert", label: "三角告警标", defaultDriver: "level" }
];

export type RgbaTuple = [number, number, number, number];

export function createRgba(width: number, height: number): RgbaBuffer {
  return { width, height, data: new Uint8ClampedArray(width * height * 4) };
}

export function cloneRgba(img: RgbaBuffer): RgbaBuffer {
  return { width: img.width, height: img.height, data: new Uint8ClampedArray(img.data) };
}

export function setPixel(img: RgbaBuffer, x: number, y: number, c: RgbaTuple): void {
  if (x < 0 || y < 0 || x >= img.width || y >= img.height) return;
  const idx = (y * img.width + x) * 4;
  img.data[idx] = c[0];
  img.data[idx + 1] = c[1];
  img.data[idx + 2] = c[2];
  img.data[idx + 3] = c[3];
}

export function getPixel(img: RgbaBuffer, x: number, y: number): RgbaTuple {
  const idx = (y * img.width + x) * 4;
  return [img.data[idx], img.data[idx + 1], img.data[idx + 2], img.data[idx + 3]];
}

export function scaleNearest(src: RgbaBuffer, targetSize: number): RgbaBuffer {
  if (src.width === targetSize && src.height === targetSize) {
    return cloneRgba(src);
  }
  const dst = createRgba(targetSize, targetSize);
  for (let y = 0; y < targetSize; y++) {
    const sy = Math.floor((y * src.height) / targetSize);
    for (let x = 0; x < targetSize; x++) {
      const sx = Math.floor((x * src.width) / targetSize);
      setPixel(dst, x, y, getPixel(src, sx, sy));
    }
  }
  return dst;
}

export function padCentered(src: RgbaBuffer, targetSize: number): RgbaBuffer {
  if (src.width === targetSize && src.height === targetSize) return cloneRgba(src);
  if (src.width <= targetSize && src.height <= targetSize) {
    const dst = createRgba(targetSize, targetSize);
    const ox = Math.floor((targetSize - src.width) / 2);
    const oy = Math.floor((targetSize - src.height) / 2);
    for (let y = 0; y < src.height; y++) {
      for (let x = 0; x < src.width; x++) {
        setPixel(dst, x + ox, y + oy, getPixel(src, x, y));
      }
    }
    return dst;
  }
  return scaleNearest(src, targetSize);
}

export function blendSourceOver(base: RgbaBuffer, overlay: RgbaBuffer): RgbaBuffer {
  const out = cloneRgba(base);
  const w = Math.min(base.width, overlay.width);
  const h = Math.min(base.height, overlay.height);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const idx = (y * base.width + x) * 4;
      const oIdx = (y * overlay.width + x) * 4;
      const sa = overlay.data[oIdx + 3] / 255;
      if (sa <= 0) continue;
      if (sa >= 1) {
        out.data[idx] = overlay.data[oIdx];
        out.data[idx + 1] = overlay.data[oIdx + 1];
        out.data[idx + 2] = overlay.data[oIdx + 2];
        out.data[idx + 3] = overlay.data[oIdx + 3];
        continue;
      }
      const da = out.data[idx + 3] / 255;
      const outA = sa + da * (1 - sa);
      if (outA <= 0) {
        out.data[idx] = 0;
        out.data[idx + 1] = 0;
        out.data[idx + 2] = 0;
        out.data[idx + 3] = 0;
        continue;
      }
      for (let c = 0; c < 3; c++) {
        const sc = overlay.data[oIdx + c] / 255;
        const dc = out.data[idx + c] / 255;
        out.data[idx + c] = Math.round(((sc * sa + dc * da * (1 - sa)) / outA) * 255);
      }
      out.data[idx + 3] = Math.round(outA * 255);
    }
  }
  return out;
}

function rgbToHslTs(r: number, g: number, b: number): [number, number, number] {
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) * 0.5;
  if (Math.abs(max - min) < 1e-6) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h: number;
  if (Math.abs(max - r) < 1e-6) {
    h = (g - b) / d + (g < b ? 6 : 0);
  } else if (Math.abs(max - g) < 1e-6) {
    h = (b - r) / d + 2;
  } else {
    h = (r - g) / d + 4;
  }
  return [h / 6, s, l];
}

function hueToRgbTs(p: number, q: number, t: number): number {
  let tt = t;
  if (tt < 0) tt += 1;
  if (tt > 1) tt -= 1;
  if (tt < 1 / 6) return p + (q - p) * 6 * tt;
  if (tt < 0.5) return q;
  if (tt < 2 / 3) return p + (q - p) * (2 / 3 - tt) * 6;
  return p;
}

function hslToRgbTs(h: number, s: number, l: number): [number, number, number] {
  if (s <= 1e-6) {
    const v = Math.max(0, Math.min(255, l * 255));
    return [v, v, v];
  }
  const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
  const p = 2 * l - q;
  return [
    Math.max(0, Math.min(255, hueToRgbTs(p, q, h + 1 / 3) * 255)),
    Math.max(0, Math.min(255, hueToRgbTs(p, q, h) * 255)),
    Math.max(0, Math.min(255, hueToRgbTs(p, q, h - 1 / 3) * 255))
  ];
}

export function blendTintPixelTs(
  r: number,
  g: number,
  b: number,
  targetRgb: [number, number, number],
  strength: number
): [number, number, number] {
  const s = Math.max(0, Math.min(1, strength));
  if (s <= 0.01) return [r, g, b];
  const [, , srcL] = rgbToHslTs(r / 255, g / 255, b / 255);
  const [tgtH, tgtS, tgtL] = rgbToHslTs(targetRgb[0] / 255, targetRgb[1] / 255, targetRgb[2] / 255);
  const colL = Math.max(0.1, Math.min(0.94, srcL * 0.65 + tgtL * 0.35));
  const col = hslToRgbTs(tgtH, tgtS, colL);
  const lum = 0.299 * r + 0.587 * g + 0.114 * b;
  const desatW = Math.min(1, s * 1.6);
  const tintW = Math.pow(s, 0.78);
  const px = [r, g, b];
  const out: [number, number, number] = [0, 0, 0];
  for (let c = 0; c < 3; c++) {
    const base = px[c] * (1 - desatW) + lum * desatW;
    const mixed = base * (1 - tintW) + col[c] * tintW;
    out[c] = Math.max(0, Math.min(255, Math.round(mixed)));
  }
  return out;
}

export function applyMoodTint(img: RgbaBuffer, mood: MoodTintLevel): RgbaBuffer {
  if (mood === "normal") return cloneRgba(img);
  const target: [number, number, number] = mood === "hot" ? [255, 68, 48] : [255, 148, 52];
  const blend = mood === "hot" ? 0.44 : 0.24;
  const out = cloneRgba(img);
  for (let i = 0; i < out.data.length; i += 4) {
    if (out.data[i + 3] === 0) continue;
    // Strictly preserve dark outlines
    if (out.data[i] < 64 && out.data[i + 1] < 64 && out.data[i + 2] < 64) continue;
    const [nr, ng, nb] = blendTintPixelTs(out.data[i], out.data[i + 1], out.data[i + 2], target, blend);
    out.data[i] = nr;
    out.data[i + 1] = ng;
    out.data[i + 2] = nb;
  }
  return out;
}

function drawPattern(
  pattern: string[],
  colors: Record<string, RgbaTuple>,
  offsetX: number,
  offsetY: number
): RgbaBuffer {
  const img = createRgba(16, 16);
  for (let dy = 0; dy < pattern.length; dy++) {
    const row = pattern[dy];
    for (let dx = 0; dx < row.length; dx++) {
      const ch = row[dx];
      if (ch !== "." && colors[ch]) {
        setPixel(img, offsetX + dx, offsetY + dy, colors[ch]);
      }
    }
  }
  return img;
}

export function renderBuiltinPropFrames(id: string, size: number): RgbaBuffer[] {
  const outline: RgbaTuple = [16, 18, 28, 255];
  const white: RgbaTuple = [255, 255, 255, 255];
  const fanBlue: RgbaTuple = [38, 160, 255, 255];
  const fanYellow: RgbaTuple = [255, 222, 48, 255];
  const tempRed: RgbaTuple = [255, 48, 48, 255];
  const tempHi: RgbaTuple = [255, 196, 196, 255];
  const pcbGreen: RgbaTuple = [36, 198, 84, 255];
  const dramDark: RgbaTuple = [34, 38, 48, 255];
  const gold: RgbaTuple = [255, 206, 28, 255];
  const amber: RgbaTuple = [255, 164, 36, 255];
  const cyan: RgbaTuple = [56, 224, 240, 255];
  const driveGray: RgbaTuple = [178, 190, 210, 255];
  const driveDark: RgbaTuple = [68, 78, 96, 255];

  let frames16: RgbaBuffer[] = [];
  switch (id) {
    case "builtin:none":
    case "none":
      return [];
    case "builtin:windmill": {
      const pal = { O: outline, B: fanBlue, W: white, Y: fanYellow };
      frames16 = [
        drawPattern(
          [
            "...OOOO...",
            "...OWBO...",
            "...OWBO...",
            "OOOOWBOOOO",
            "OBBBYYWWWO",
            "OWWWYYBBBO",
            "OOOOBWOOOO",
            "...OBWO...",
            "...OBWO...",
            "...OOOO..."
          ],
          pal,
          6,
          6
        ),
        drawPattern(
          [
            ".OO....OO.",
            "OWBO..OWWO",
            "OWWBOOWBWO",
            ".OWBBWWBO.",
            "..OWYYBO..",
            "..OBYYWO..",
            ".OBWWBBWO.",
            "OWBWOOBWWO",
            "OWWO..OBWO",
            ".OO....OO."
          ],
          pal,
          6,
          6
        )
      ];
      break;
    }
    case "builtin:thermometer":
      frames16 = [
        drawPattern(
          [
            "..OOO..",
            ".OWWWO.",
            ".OWRWO.",
            ".OWRWO.",
            ".OWRWO.",
            ".OWRWO.",
            ".OWRWO.",
            "OORRROO",
            "ORRRRRO",
            "ORHRRRO",
            "ORRRRRO",
            ".ORRRO.",
            "..OOO.."
          ],
          { O: outline, W: white, R: tempRed, H: tempHi },
          9,
          3
        )
      ];
      break;
    case "builtin:mem_bar":
      frames16 = [
        drawPattern(
          [
            "OOOOOOOOOOOO",
            "OGGGGGGGGGGO",
            "OGCCGCCGCCGO",
            "OGCCGCCGCCGO",
            "OGGGGGGGGGGO",
            "OYYYYOOYYYYO",
            "OYOYO..OYOYO",
            ".O.O....O.O."
          ],
          { O: outline, G: pcbGreen, C: dramDark, Y: gold },
          4,
          8
        )
      ];
      break;
    case "builtin:battery": {
      const pal = { O: outline, W: white, G: pcbGreen, A: amber };
      frames16 = [
        drawPattern(
          [
            "OOOOOOOOO.",
            "OGGGWGGGOO",
            "OGGGWGGGGO",
            "OGGGWGGGGO",
            "OGGGWGGGGO",
            "OGGGWGGGOO",
            "OOOOOOOOO."
          ],
          pal,
          5,
          8
        ),
        drawPattern(
          [
            "OOOOOOOOO.",
            "OAAAWGGGOO",
            "OAAAWGGGGO",
            "OAAAWGGGGO",
            "OAAAWGGGGO",
            "OAAAWGGGOO",
            "OOOOOOOOO."
          ],
          pal,
          5,
          8
        )
      ];
      break;
    }
    case "builtin:bolt": {
      const pal = { O: outline, Y: fanYellow, W: white, A: amber };
      frames16 = [
        drawPattern(
          [
            "....OOOO.",
            "...OYYYO.",
            "..OYYWYO.",
            ".OYYWYO..",
            "OYYWOOOO.",
            "OYYYYYYYO",
            ".OOOOYYYO",
            "...OYYYO.",
            "..OYYYO..",
            "..OYYO...",
            "..OOO...."
          ],
          pal,
          6,
          4
        ),
        drawPattern(
          [
            "....OOOO.",
            "...OWWWO.",
            "..OWWWYO.",
            ".OWWYYO..",
            "OWYYOOOO.",
            "OWWWYYYYO",
            ".OOOOWYYO",
            "...OWYYO.",
            "..OAYYO..",
            "..OAYO...",
            "..OOO...."
          ],
          pal,
          6,
          4
        )
      ];
      break;
    }
    case "builtin:disk": {
      const pal = { O: outline, L: driveGray, D: driveDark, G: pcbGreen, C: cyan, W: white };
      frames16 = [
        drawPattern(
          [
            ".OOOOOOOO.",
            "OLLLLLLLLO",
            "OLDDDDDDLO",
            "OLDDDDDDLO",
            "OLLLLLLLLO",
            "ODDDDDDDDO",
            "ODGGWDDDDO",
            "ODDDDDDDDO",
            ".OOOOOOOO."
          ],
          pal,
          5,
          6
        ),
        drawPattern(
          [
            ".OOOOOOOO.",
            "OLLLLLLLLO",
            "OLDDDDDDLO",
            "OLDDDDDDLO",
            "OLLLLLLLLO",
            "ODDDDDDDDO",
            "ODCCWDDDDO",
            "ODDDDDDDDO",
            ".OOOOOOOO."
          ],
          pal,
          5,
          6
        )
      ];
      break;
    }
    case "builtin:alert": {
      const pal = { O: outline, Y: fanYellow, R: tempRed, W: white };
      frames16 = [
        drawPattern(
          [
            "...OOO...",
            "..OYYYO..",
            "..OYOYO..",
            ".OYYOYYO.",
            ".OYYOYYO.",
            "OYYYOYYYO",
            "OYYYYYYYO",
            "OYYYOYYYO",
            "OYYYYYYYO",
            ".OOOOOOO."
          ],
          pal,
          6,
          5
        ),
        drawPattern(
          [
            "...OOO...",
            "..ORRRO..",
            "..ORWRO..",
            ".ORRWWRRO",
            ".ORRWWRRO",
            "ORRRWRRRO",
            "ORRRRRRRO",
            "ORRRWRRRO",
            "ORRRRRRRO",
            ".OOOOOOO."
          ],
          pal,
          6,
          5
        )
      ];
      break;
    }
    default:
      return [];
  }

  return size === 16 ? frames16 : frames16.map((f) => scaleNearest(f, size));
}

export interface StarterTemplateInfo {
  id: string;
  name: string;
  base16: RgbaBuffer;
}

export function getLv0StarterTemplates(): StarterTemplateInfo[] {
  const drop = drawPattern(
    [
      ".......OO.......",
      "......OBBO......",
      ".....OBHHBO.....",
      "....OBHHHHBO....",
      "...OBHBBBBHBO...",
      "..OBBBBBBBBBBBO.",
      ".OBBEEBBBBEEBBO.",
      ".OBBGEBBBBGEBBO.",
      ".OBPCBBBBBBCPBO.",
      ".OBBBBBMMBBBBBO.",
      ".OBBBBBBBBBBBBO.",
      ".OBSSSSSSSSSSBO.",
      "..OSSSSSSSSSSO..",
      "...OSSSSSSSSO...",
      "....OOOOOOOO...."
    ],
    {
      O: [20, 24, 40, 255],
      B: [44, 218, 210, 255],
      H: [176, 255, 250, 255],
      S: [24, 158, 168, 255],
      E: [16, 20, 38, 255],
      G: [255, 255, 255, 255],
      M: [20, 26, 48, 255],
      C: [255, 118, 156, 255],
      P: [44, 218, 210, 255]
    },
    0,
    1
  );

  const cat = drawPattern(
    [
      "..OO........OO..",
      ".OBBO......OBBO.",
      ".OBBBOOOOOOBBBO.",
      ".OBHHHHHHHHHHBO.",
      ".OBHBBBBBBBBHBO.",
      ".OBBBBBBBBBBBBO.",
      ".OBBEEBBBBEEBBO.",
      ".OBBGEBBBBGEBBO.",
      ".OBCBBBBBBBBBCBO",
      ".OBBBBBMMBBBBBO.",
      ".OBBBBBBBBBBBBO.",
      "..OBSSSSSSSSBO..",
      "..OSSSSSSSSSSO..",
      "...OSSSSSSSSO...",
      "....OSSSSSSO....",
      ".....OOOOOO....."
    ],
    {
      O: [26, 12, 46, 255],
      B: [158, 82, 242, 255],
      H: [232, 196, 255, 255],
      S: [110, 44, 190, 255],
      E: [0, 250, 220, 255],
      G: [255, 255, 255, 255],
      M: [26, 14, 44, 255],
      C: [255, 116, 196, 255]
    },
    0,
    0
  );

  const orb = drawPattern(
    [
      "....OOOOOOOO....",
      "..OOHHHHHHHHOO..",
      ".OHHBBBBBBBBHHO.",
      ".OBBBBBBBBBBBBO.",
      "OBBBEEEEEEEEBBBO",
      "OBBECCCCCCCCEBBO",
      "OBBECGGCCGGCEBBO",
      "OBBECCCCCCCCEBBO",
      "OBBBEEEEEEEEBBBO",
      ".OBBBBBBBBBBBBO.",
      ".OBSSSSSSSSSSBO.",
      "..OSSSSSSSSSSO..",
      "...OSSSSSSSSO...",
      "....OOOOOOOO...."
    ],
    {
      O: [18, 24, 34, 255],
      B: [76, 148, 255, 255],
      H: [188, 224, 255, 255],
      S: [40, 96, 200, 255],
      E: [18, 26, 44, 255],
      C: [30, 44, 72, 255],
      G: [96, 250, 220, 255]
    },
    0,
    2
  );

  return [
    { id: "water_drop", name: "PulseSprite水滴 (官方默认)", base16: drop },
    { id: "cat_sprite", name: "青紫猫耳 (备选)", base16: cat },
    { id: "cyber_orb", name: "核心视界机", base16: orb }
  ];
}
