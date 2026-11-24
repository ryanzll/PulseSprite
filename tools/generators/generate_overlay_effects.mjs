import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import {
  createRgba,
  getPixel,
  scaleNearest,
  setPixel
} from "../../studio/src/core/builtinProps.ts";
import { encodeRgbaPng } from "../../studio/src/core/pngEncoder.ts";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..", "..");
const outRoot = path.join(repoRoot, "assets", "overlay_effects");

const MASTER = 32;
const OUTPUT = 64;

// Universal centered character face safe-zone on 32x32 grid
const FACE_SAFE_ZONE = { xMin: 11, xMax: 20, yMin: 12, yMax: 21 };

// =========================================================================
// PALETTES (all light effects include dark outlines/rims for contrast)
// =========================================================================

const SWEAT = {
  O: [20, 36, 66, 255],
  B: [78, 188, 255, 255],
  S: [40, 128, 222, 255],
  H: [236, 252, 255, 255],
  T: [110, 208, 255, 215]
};

const FIRE = {
  O: [64, 16, 14, 235],
  R: [236, 52, 36, 245],
  M: [255, 118, 34, 245],
  Y: [255, 214, 58, 250],
  W: [255, 252, 196, 255]
};

const ELECTRIC = {
  O: [18, 34, 58, 245],
  C: [56, 226, 255, 255],
  B: [36, 148, 255, 250],
  Y: [255, 234, 72, 255],
  W: [242, 254, 255, 255]
};

const STAR = {
  O: [54, 34, 14, 255],
  G: [255, 214, 54, 255],
  H: [255, 252, 206, 255],
  M: [92, 242, 204, 255]
};

const HEART = {
  O: [62, 18, 36, 255],
  P: [255, 92, 148, 255],
  H: [255, 206, 228, 255],
  S: [212, 46, 108, 255]
};

const ANGER = {
  O: [62, 14, 22, 255],
  R: [248, 54, 64, 255],
  H: [255, 174, 168, 255],
  B: [44, 62, 108, 240],
  L: [142, 178, 236, 235]
};

// =========================================================================
// PRIMITIVE PIXEL HELPERS
// =========================================================================

function drawDrop(buf, x, y, size = "md") {
  let pat;
  if (size === "xs") {
    pat = [
      ".O.",
      "OHO",
      ".O."
    ];
  } else if (size === "sm") {
    pat = [
      ".O.",
      "OHO",
      "OBO",
      ".O."
    ];
  } else if (size === "md") {
    pat = [
      ".OO.",
      "OHBO",
      "OBSO",
      "OBSO",
      ".OO."
    ];
  } else {
    pat = [
      "..O..",
      ".OHO.",
      "OHBBO",
      "OBBSO",
      "OBSSO",
      ".OOO."
    ];
  }
  const map = { O: SWEAT.O, B: SWEAT.B, S: SWEAT.S, H: SWEAT.H };
  for (let py = 0; py < pat.length; py++) {
    for (let px = 0; px < pat[py].length; px++) {
      const ch = pat[py][px];
      if (ch !== ".") setPixel(buf, x + px, y + py, map[ch]);
    }
  }
}

function drawSplashTick(buf, x, y, tx, ty) {
  setPixel(buf, x, y - 1, SWEAT.O);
  setPixel(buf, x - 1, y, SWEAT.O);
  setPixel(buf, x + 1, y, SWEAT.O);
  setPixel(buf, x, y + 1, SWEAT.O);
  setPixel(buf, x, y, SWEAT.H);
  setPixel(buf, x + tx, y + ty, SWEAT.S);
}

function drawSteamWisp(buf, x, yBase, height, phase, warm = false) {
  const edge = warm ? [118, 76, 82, 215] : [76, 90, 114, 215];
  const fill = warm ? [255, 224, 218, 240] : [236, 244, 252, 240];
  for (let i = 0; i < height; i++) {
    const wave = Math.round(Math.sin((i + phase * 1.4) * 0.95));
    const px = x + wave;
    const py = yBase - i;
    setPixel(buf, px - 1, py, edge);
    setPixel(buf, px, py, fill);
    setPixel(buf, px + 1, py, edge);
  }
}

function drawSteamPuff(buf, cx, cy, r, warm = false) {
  const edge = warm ? [126, 72, 80, 225] : [78, 92, 118, 225];
  const shade = warm ? [255, 198, 192, 238] : [184, 204, 228, 238];
  const core = warm ? [255, 246, 240, 250] : [248, 252, 255, 250];
  const r2 = r * r;
  const rIn = Math.max(0.3, (r - 0.85) * (r - 0.85));
  for (let dy = -Math.ceil(r) - 1; dy <= Math.ceil(r) + 1; dy++) {
    for (let dx = -Math.ceil(r) - 1; dx <= Math.ceil(r) + 1; dx++) {
      const d2 = dx * dx + dy * dy;
      if (d2 <= r2) {
        if (d2 >= rIn) setPixel(buf, cx + dx, cy + dy, edge);
        else if (dy > 0 && dx > 0) setPixel(buf, cx + dx, cy + dy, shade);
        else setPixel(buf, cx + dx, cy + dy, core);
      }
    }
  }
}

function drawEmber(buf, x, y, bright = false) {
  setPixel(buf, x, y - 1, FIRE.O);
  setPixel(buf, x - 1, y, FIRE.O);
  setPixel(buf, x + 1, y, FIRE.O);
  setPixel(buf, x, y + 1, FIRE.O);
  setPixel(buf, x, y, bright ? FIRE.Y : FIRE.R);
}

function drawFlameTongue(buf, cx, yBottom, h, halfW, lean = 0, core = "Y") {
  for (let i = 0; i < h; i++) {
    const t = i / Math.max(1, h - 1);
    const w = Math.max(0.5, halfW * (1 - t * 0.85));
    const rowCx = cx + lean * t;
    const x0 = Math.round(rowCx - w);
    const x1 = Math.round(rowCx + w);
    const y = yBottom - i;
    setPixel(buf, x0 - 1, y, FIRE.O);
    setPixel(buf, x1 + 1, y, FIRE.O);
    for (let x = x0; x <= x1; x++) {
      const dist = Math.abs(x - rowCx) / Math.max(0.6, w);
      let col = FIRE.R;
      if (t < 0.35 && dist < 0.45) col = core === "W" ? FIRE.W : FIRE.Y;
      else if (t < 0.65 && dist < 0.72) col = FIRE.M;
      setPixel(buf, x, y, col);
    }
  }
  const tipX = Math.round(cx + lean);
  setPixel(buf, tipX, yBottom - h, FIRE.O);
}

function drawZ(buf, ox, oy, size = "md") {
  const O = [22, 34, 62, 255];
  const B = [128, 212, 255, 255];
  const H = [228, 248, 255, 255];
  let pat;
  if (size === "sm") {
    pat = [
      "OOOO",
      "OHBO",
      ".OBO",
      "OBOO",
      "OBBO",
      "OOOO"
    ];
  } else if (size === "md") {
    pat = [
      "OOOOO",
      "OHHBO",
      "OOOBO",
      ".OBOO",
      "OBOOO",
      "OBBBO",
      "OOOOO"
    ];
  } else {
    pat = [
      "OOOOOO",
      "OHHHBO",
      "OOOOBO",
      "..OBOO",
      ".OBOO.",
      "OBOOOO",
      "OBBBBO",
      "OOOOOO"
    ];
  }
  const map = { O, B, H };
  for (let py = 0; py < pat.length; py++) {
    for (let px = 0; px < pat[py].length; px++) {
      const ch = pat[py][px];
      if (ch !== ".") setPixel(buf, ox + px, oy + py, map[ch]);
    }
  }
}

function drawBubble(buf, bx, by, rad) {
  for (let py = -4; py <= 4; py++) {
    for (let px = -4; px <= 4; px++) {
      const d = Math.hypot(px, py);
      if (d <= rad) {
        if (d >= rad - 0.85) setPixel(buf, bx + px, by + py, [32, 62, 108, 225]);
        else setPixel(buf, bx + px, by + py, [196, 240, 255, 190]);
      }
    }
  }
  setPixel(buf, bx - 1, by - 1, [255, 255, 255, 245]);
}

function drawStar(buf, cx, cy, size = "md", colorKey = "G") {
  const O = STAR.O;
  const F = STAR[colorKey] ?? STAR.G;
  const H = STAR.H;
  if (size === "xs") {
    setPixel(buf, cx, cy - 1, O);
    setPixel(buf, cx, cy + 1, O);
    setPixel(buf, cx - 1, cy, O);
    setPixel(buf, cx + 1, cy, O);
    setPixel(buf, cx, cy, F);
  } else if (size === "sm") {
    setPixel(buf, cx, cy - 2, O);
    setPixel(buf, cx, cy + 2, O);
    setPixel(buf, cx - 2, cy, O);
    setPixel(buf, cx + 2, cy, O);
    setPixel(buf, cx, cy - 1, F);
    setPixel(buf, cx, cy + 1, F);
    setPixel(buf, cx - 1, cy, F);
    setPixel(buf, cx + 1, cy, F);
    setPixel(buf, cx, cy, H);
  } else {
    const pts = [
      [0, -3, O],
      [-1, -2, O], [0, -2, F], [1, -2, O],
      [-3, 0, O], [-2, -1, O], [-2, 0, F], [-2, 1, O],
      [-1, -1, F], [0, -1, H], [1, -1, F],
      [-1, 0, H], [0, 0, H], [1, 0, F],
      [-1, 1, F], [0, 1, F], [1, 1, F],
      [2, -1, O], [2, 0, F], [2, 1, O], [3, 0, O],
      [-1, 2, O], [0, 2, F], [1, 2, O],
      [0, 3, O]
    ];
    for (const [dx, dy, col] of pts) setPixel(buf, cx + dx, cy + dy, col);
  }
}

function drawBoltSegment(buf, points, useYellow = false, thick = false) {
  const fill = useYellow ? ELECTRIC.Y : ELECTRIC.C;
  const core = ELECTRIC.W;
  const edge = ELECTRIC.O;
  const pathPts = [];
  for (let i = 0; i < points.length - 1; i++) {
    let [x0, y0] = points[i];
    const [x1, y1] = points[i + 1];
    const steps = Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0), 1);
    for (let s = 0; s <= steps; s++) {
      const px = Math.round(x0 + ((x1 - x0) * s) / steps);
      const py = Math.round(y0 + ((y1 - y0) * s) / steps);
      pathPts.push([px, py]);
    }
  }
  for (const [px, py] of pathPts) {
    for (const [ox, oy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
      setPixel(buf, px + ox, py + oy, edge);
    }
  }
  for (let i = 0; i < pathPts.length; i++) {
    const [px, py] = pathPts[i];
    setPixel(buf, px, py, i % 3 === 1 ? core : fill);
    if (thick) {
      setPixel(buf, px + 1, py, fill);
    }
  }
}

function drawAngerVein(buf, ox, oy, size = "md") {
  const O = ANGER.O;
  const R = ANGER.R;
  const H = ANGER.H;
  const pat =
    size === "sm"
      ? [
          ".OO.OO.",
          "ORROORO",
          "OOROROO",
          ".OOROO.",
          "OOROROO",
          "ORROORO",
          ".OO.OO."
        ]
      : [
          ".OO...OO.",
          "ORRO.ORRO",
          "OOROOOROO",
          ".OORHRRO.",
          "..OOROO..",
          ".OORHRRO.",
          "OOROOOROO",
          "ORRO.ORRO",
          ".OO...OO."
        ];
  const map = { O, R, H };
  for (let py = 0; py < pat.length; py++) {
    for (let px = 0; px < pat[py].length; px++) {
      const ch = pat[py][px];
      if (ch !== ".") setPixel(buf, ox + px, oy + py, map[ch]);
    }
  }
}

function drawHeart(buf, ox, oy, small = false) {
  const pat = small
    ? [
        ".OO.OO.",
        "OPPOPPO",
        "OPPPPPO",
        ".OPPPO.",
        "..OPO..",
        "...O..."
      ]
    : [
        ".OO..OO.",
        "OHPOOPPO",
        "OHPPPPPO",
        "OPPPPPPO",
        ".OPPPPO.",
        "..OPPO..",
        "...OO..."
      ];
  const map = { O: HEART.O, P: HEART.P, H: HEART.H };
  for (let py = 0; py < pat.length; py++) {
    for (let px = 0; px < pat[py].length; px++) {
      const ch = pat[py][px];
      if (ch !== ".") setPixel(buf, ox + px, oy + py, map[ch]);
    }
  }
}

function drawMusicNote(buf, ox, oy) {
  const O = [24, 34, 62, 255];
  const M = [92, 242, 204, 255];
  const H = [226, 255, 248, 255];
  const pat = [
    "...OOO..",
    "...OMMO.",
    "...OMMMO",
    "...OMOOO",
    "...OMO..",
    ".OOOMO..",
    "OHMMMO..",
    "OMMMMO..",
    ".OOOO..."
  ];
  const map = { O, M, H };
  for (let py = 0; py < pat.length; py++) {
    for (let px = 0; px < pat[py].length; px++) {
      const ch = pat[py][px];
      if (ch !== ".") setPixel(buf, ox + px, oy + py, map[ch]);
    }
  }
}

// =========================================================================
// 8 PURE OVERLAY FAMILIES × 5 LEVELS × 4 FRAMES
// =========================================================================

function buildAllFamilies() {
  const families = [];

  // -----------------------------------------------------------------------
  // 1. 01_sweat (出汗 5 级：微汗 -> 小汗 -> 中汗 -> 大汗 -> 爆汗瀑布)
  // -----------------------------------------------------------------------
  families.push({
    id: "01_sweat",
    short: "sweat",
    title: "出汗特效（5 级渐强）",
    keepFaceClear: true,
    levelTitles: ["Lv1 微汗（单颗凝结）", "Lv2 小汗（连续滴落）", "Lv3 中汗（双侧流汗）", "Lv4 大汗（急汗飞溅）", "Lv5 爆汗（满屏瀑布）"],
    levels: [
      // Lv1: 1 small drop forming & gently sliding on upper-right temple
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const ys = [11, 12, 14, 15];
        drawDrop(b, 22, ys[f], f === 1 || f === 2 ? "sm" : "xs");
        return b;
      }),
      // Lv2: 1 medium sliding drop + 1 small nascent bead on right side
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        drawDrop(b, 22, 10 + f * 2, f === 1 || f === 2 ? "md" : "sm");
        if (f >= 2) drawDrop(b, 25, 9 + (f - 2) * 2, "xs");
        else drawDrop(b, 26, 17 + f * 2, "xs");
        return b;
      }),
      // Lv3: Bilateral sweating (right medium/large + left sliding drop)
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const rY = [10, 12, 14, 16][f];
        const lY = [14, 16, 10, 12][f];
        drawDrop(b, 22, rY, f % 2 === 0 ? "md" : "lg");
        drawDrop(b, 5, lY, "md");
        drawDrop(b, 26, 18 - f, "xs");
        return b;
      }),
      // Lv4: Heavy bilateral sweating (4 drops + 2 flying splash ticks)
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        if (f === 0) {
          drawDrop(b, 22, 10, "lg");
          drawDrop(b, 4, 12, "md");
          drawDrop(b, 25, 19, "sm");
          drawSplashTick(b, 28, 14, -1, 0);
          drawSplashTick(b, 2, 18, 1, -1);
        } else if (f === 1) {
          drawDrop(b, 23, 13, "md");
          drawDrop(b, 3, 15, "lg");
          drawDrop(b, 6, 9, "sm");
          drawSplashTick(b, 29, 18, -1, -1);
          drawSplashTick(b, 2, 11, 1, 1);
        } else if (f === 2) {
          drawDrop(b, 22, 15, "lg");
          drawDrop(b, 4, 10, "md");
          drawDrop(b, 24, 9, "sm");
          drawSplashTick(b, 28, 11, -1, 1);
          drawSplashTick(b, 2, 20, 1, -1);
        } else {
          drawDrop(b, 23, 10, "md");
          drawDrop(b, 5, 16, "lg");
          drawDrop(b, 25, 17, "sm");
          drawSplashTick(b, 29, 15, -1, 0);
          drawSplashTick(b, 3, 12, 1, 1);
        }
        return b;
      }),
      // Lv5: Torrential panic sweat cascade on both sides + top & bottom splashes
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const shift = f % 2;
        drawDrop(b, 21 + shift, 8 + ((f * 3) % 7), "lg");
        drawDrop(b, 24, 16 + ((f * 2) % 6), "lg");
        drawDrop(b, 27 - shift, 11 + ((f * 3) % 6), "md");
        drawDrop(b, 5 - shift, 9 + (((f + 2) * 3) % 7), "lg");
        drawDrop(b, 2, 16 + (((f + 1) * 2) % 6), "lg");
        drawDrop(b, 7, 20 - ((f * 2) % 5), "md");
        drawSplashTick(b, 29, 7 + f * 2, -1, 1);
        drawSplashTick(b, 29, 24 - f * 2, -1, -1);
        drawSplashTick(b, 1, 8 + ((f * 2) % 6), 1, 1);
        drawSplashTick(b, 1, 24 - ((f * 2) % 5), 1, -1);
        drawSplashTick(b, 22 + f, 5, -1, 1);
        drawSplashTick(b, 9 - f, 5, 1, 1);
        return b;
      })
    ]
  });

  // -----------------------------------------------------------------------
  // 2. 02_steam (头顶蒸汽/冒烟 5 级：微热 -> 轻雾 -> 白烟 -> 滚滚热汽 -> 高压喷汽)
  // -----------------------------------------------------------------------
  families.push({
    id: "02_steam",
    short: "steam",
    title: "头顶蒸汽（5 级渐强）",
    keepFaceClear: false,
    levelTitles: ["Lv1 微温热气", "Lv2 轻雾双缕", "Lv3 持续白烟", "Lv4 滚滚浓汽", "Lv5 高压喷汽"],
    levels: [
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        drawSteamWisp(b, 15, 9 - (f % 2), 4, f, false);
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        drawSteamWisp(b, 12, 9 - (f % 2), 4, f, false);
        drawSteamWisp(b, 19, 8 - ((f + 1) % 2), 4, f + 2, false);
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const pts = [
          [[12, 6, 2.2], [19, 4, 2.3], [16, 8, 1.7]],
          [[11, 4, 2.2], [19, 2, 2.1], [15, 7, 1.9]],
          [[12, 2, 2.3], [18, 5, 2.2], [15, 8, 1.7]],
          [[11, 5, 2.1], [20, 3, 2.2], [15, 7, 1.8]]
        ];
        for (const [sx, sy, sr] of pts[f]) drawSteamPuff(b, sx, sy, sr, false);
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const pts = [
          [[11, 6, 2.4], [20, 4, 2.6], [15, 2, 2.1], [16, 8, 1.9]],
          [[10, 4, 2.5], [21, 2, 2.4], [15, 7, 2.2], [17, 3, 2.0]],
          [[11, 2, 2.6], [19, 5, 2.5], [14, 7, 2.1], [21, 2, 1.9]],
          [[10, 5, 2.4], [20, 3, 2.6], [15, 2, 2.2], [17, 8, 1.9]]
        ];
        for (const [sx, sy, sr] of pts[f]) drawSteamPuff(b, sx, sy, sr, true);
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        // Kettle-style pressurized top + side jets
        const s = f % 2;
        drawSteamPuff(b, 15, 7 - s, 2.5, true);
        drawSteamPuff(b, 11 - s, 4, 2.6, true);
        drawSteamPuff(b, 20 + s, 4, 2.6, true);
        drawSteamPuff(b, 7, 3 + s, 2.0, true);
        drawSteamPuff(b, 24, 3 + (1 - s), 2.0, true);
        drawSteamPuff(b, 15 + (s ? 1 : -1), 2, 2.1, true);
        drawSteamWisp(b, 6, 10 - s, 4, f, true);
        drawSteamWisp(b, 25, 10 - (1 - s), 4, f + 1, true);
        return b;
      })
    ]
  });

  // -----------------------------------------------------------------------
  // 3. 03_fire_aura (燃烧火焰气场 5 级：火星 -> 小火苗 -> 半圈火焰 -> 熊熊烈焰 -> 极限圣焰)
  // -----------------------------------------------------------------------
  families.push({
    id: "03_fire_aura",
    short: "fire",
    title: "火焰气场（5 级渐强）",
    keepFaceClear: true,
    levelTitles: ["Lv1 零星火星", "Lv2 两侧小火苗", "Lv3 底座半圈火焰", "Lv4 双侧熊熊烈焰", "Lv5 全周极限爆燃"],
    levels: [
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        drawEmber(b, 6 + (f % 2), 25 - f * 2, f % 2 === 0);
        drawEmber(b, 25 - (f % 2), 22 - ((f + 2) % 4) * 2, f % 2 === 1);
        drawEmber(b, 15 + (f - 1), 29, true);
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        drawFlameTongue(b, 6, 28, 6 + (f % 2) * 2, 1.5, -0.5);
        drawFlameTongue(b, 25, 28, 7 - (f % 2) * 2, 1.5, 0.5);
        drawEmber(b, 4, 18 - f, f % 2 === 0);
        drawEmber(b, 27, 17 - ((f + 1) % 3), f % 2 === 1);
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const h1 = 8 + (f % 2) * 2;
        const h2 = 9 - (f % 2) * 2;
        drawFlameTongue(b, 6, 29, h1, 2.0, -0.8);
        drawFlameTongue(b, 25, 29, h2, 2.0, 0.8);
        drawFlameTongue(b, 11, 30, 5 + (f % 2), 2.0, -0.3);
        drawFlameTongue(b, 20, 30, 6 - (f % 2), 2.0, 0.3);
        drawFlameTongue(b, 15.5, 30, 5 + ((f + 1) % 2), 2.2, 0);
        drawEmber(b, 4, 15 - f, true);
        drawEmber(b, 27, 14 - ((f + 2) % 4), false);
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const alt = f % 2;
        drawFlameTongue(b, 5, 29, 14 + alt * 2, 2.6, -1.2, "W");
        drawFlameTongue(b, 26, 29, 15 - alt * 2, 2.6, 1.2, "W");
        drawFlameTongue(b, 9, 30, 9 + alt, 2.4, -0.5);
        drawFlameTongue(b, 22, 30, 10 - alt, 2.4, 0.5);
        drawFlameTongue(b, 15.5, 30, 7 + ((f + 1) % 2), 3.0, 0, "W");
        drawEmber(b, 3, 10 - (f % 3), true);
        drawEmber(b, 28, 9 - ((f + 1) % 3), true);
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const alt = f % 2;
        // Full blazing surround (still keeping center face x:11..20, y:12..21 strictly clear!)
        drawFlameTongue(b, 5, 29, 20 + alt * 2, 3.0, -1.5, "W");
        drawFlameTongue(b, 26, 29, 21 - alt * 2, 3.0, 1.5, "W");
        drawFlameTongue(b, 8, 30, 7 + alt, 2.2, -0.6, "W");
        drawFlameTongue(b, 23, 30, 8 - alt, 2.2, 0.6, "W");
        drawFlameTongue(b, 15.5, 30, 6 + alt, 3.5, 0, "W");
        // Crown flames above head
        drawFlameTongue(b, 11, 10, 6 + alt * 2, 1.8, -0.8, "W");
        drawFlameTongue(b, 20, 10, 7 - alt * 2, 1.8, 0.8, "W");
        drawFlameTongue(b, 15.5, 9, 6 + ((f + 1) % 2), 2.0, (f % 2) ? 0.5 : -0.5, "W");
        drawEmber(b, 2, 6 + alt * 2, true);
        drawEmber(b, 29, 6 + (1 - alt) * 2, true);
        return b;
      })
    ]
  });

  // -----------------------------------------------------------------------
  // 4. 04_sleep_zzz (打盹犯困 5 级：微困 -> 轻盹 -> 三连Z -> 酣睡冒泡 -> 深度睡死)
  // -----------------------------------------------------------------------
  families.push({
    id: "04_sleep_zzz",
    short: "sleep",
    title: "打盹犯困（5 级渐强）",
    keepFaceClear: false,
    levelTitles: ["Lv1 微困小 z", "Lv2 轻盹双 z", "Lv3 熟睡三连 Z", "Lv4 酣睡鼻涕泡", "Lv5 深度呼噜梦乡"],
    levels: [
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        drawZ(b, 23 + (f % 2), 9 - f, "sm");
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        drawZ(b, 20 + (f % 2), 11 - (f % 2), "sm");
        drawZ(b, 24, 5 - (f >= 2 ? 1 : 0), "md");
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const bob = f % 2;
        drawZ(b, 19, 13 - bob, "sm");
        drawZ(b, 22, 7 - (1 - bob), "md");
        drawZ(b, 25, 1 + bob, "md");
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const rad = [1.8, 2.5, 3.0, 2.2][f];
        drawBubble(b, 19, 21, rad);
        drawZ(b, 18, 13 - (f % 2), "sm");
        drawZ(b, 22, 8 - ((f + 1) % 2), "md");
        drawZ(b, 25, 1 + (f % 2), "lg");
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const rad = [2.0, 2.9, 3.5, 2.6][f];
        drawBubble(b, 19, 21, rad);
        drawZ(b, 18, 13 - (f % 2), "sm");
        drawZ(b, 22, 7 - ((f + 1) % 2), "md");
        drawZ(b, 25, 1 + (f % 2), "lg");
        drawStar(b, 5, 7 + (f % 2), f % 2 === 0 ? "sm" : "xs", "M");
        drawStar(b, 9, 3 + ((f + 1) % 2), f % 2 === 1 ? "sm" : "xs", "G");
        return b;
      })
    ]
  });

  // -----------------------------------------------------------------------
  // 5. 05_dizzy_stars (头顶晕眩转圈 5 级：微晃星点 -> 单星 -> 双星 -> 三星 -> 四星漩涡)
  // -----------------------------------------------------------------------
  families.push({
    id: "05_dizzy_stars",
    short: "dizzy",
    title: "晕眩转圈（5 级渐强）",
    keepFaceClear: false,
    levelTitles: ["Lv1 微晃星点", "Lv2 单星绕圈", "Lv3 双星环绕", "Lv4 三星光环", "Lv5 四星大晕眩"],
    levels: [
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const xs = [13, 15, 18, 16];
        drawStar(b, xs[f], 5 - (f % 2), f % 2 === 0 ? "sm" : "xs");
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const a = (f * Math.PI) / 2;
        const x = Math.round(15.5 + Math.cos(a) * 8);
        const y = Math.round(5.0 + Math.sin(a) * 2.2);
        drawStar(b, x, y, Math.sin(a) >= 0 ? "md" : "sm");
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const stars = [0, Math.PI].map((base) => {
          const a = base + (f * Math.PI) / 2;
          return {
            x: Math.round(15.5 + Math.cos(a) * 8.5),
            y: Math.round(5.0 + Math.sin(a) * 2.4),
            front: Math.sin(a) >= 0
          };
        });
        stars.sort((u, v) => Number(u.front) - Number(v.front));
        for (const s of stars) drawStar(b, s.x, s.y, s.front ? "md" : "sm");
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        for (let k = 0; k < 12; k++) {
          if ((k + f) % 2 === 0) {
            const a = (k * Math.PI * 2) / 12;
            setPixel(
              b,
              Math.round(15.5 + Math.cos(a) * 9.0),
              Math.round(5.0 + Math.sin(a) * 2.5),
              [140, 112, 48, 180]
            );
          }
        }
        const stars = [0, 2.094, 4.188].map((base) => {
          const a = base + (f * Math.PI) / 2;
          return {
            x: Math.round(15.5 + Math.cos(a) * 9.0),
            y: Math.round(5.0 + Math.sin(a) * 2.5),
            front: Math.sin(a) >= 0
          };
        });
        stars.sort((u, v) => Number(u.front) - Number(v.front));
        for (const s of stars) drawStar(b, s.x, s.y, s.front ? "md" : "sm");
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        for (let k = 0; k < 16; k++) {
          const a = (k * Math.PI * 2) / 16 + (f * Math.PI) / 8;
          setPixel(
            b,
            Math.round(15.5 + Math.cos(a) * 9.8),
            Math.round(5.5 + Math.sin(a) * 2.8),
            k % 2 === 0 ? STAR.G : [82, 54, 24, 200]
          );
        }
        const stars = [0, Math.PI / 2, Math.PI, (Math.PI * 3) / 2].map((base) => {
          const a = base + (f * Math.PI) / 4;
          return {
            x: Math.round(15.5 + Math.cos(a) * 9.8),
            y: Math.round(5.5 + Math.sin(a) * 2.8),
            front: Math.sin(a) >= 0
          };
        });
        stars.sort((u, v) => Number(u.front) - Number(v.front));
        for (const s of stars) drawStar(b, s.x, s.y, s.front ? "md" : "sm");
        drawStar(b, 4 + (f % 2), 9, "xs", "M");
        drawStar(b, 27 - (f % 2), 9, "xs", "M");
        return b;
      })
    ]
  });

  // -----------------------------------------------------------------------
  // 6. 06_electric_spark (电流充能 5 级：静电 -> 电花 -> 双侧电弧 -> 高压环绕 -> 雷电超载)
  // -----------------------------------------------------------------------
  families.push({
    id: "06_electric_spark",
    short: "spark",
    title: "电流充能（5 级渐强）",
    keepFaceClear: true,
    levelTitles: ["Lv1 微弱静电", "Lv2 跳动电花", "Lv3 双侧电弧", "Lv4 高压电环", "Lv5 雷电超载"],
    levels: [
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        if (f % 2 === 0) drawBoltSegment(b, [[24, 11], [26, 13], [24, 15]], false);
        else drawBoltSegment(b, [[6, 17], [4, 19], [6, 21]], false);
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const yOff = f % 2;
        drawBoltSegment(b, [[24, 9 + yOff], [27, 12], [23, 15], [26, 18]], f % 2 === 0);
        drawBoltSegment(b, [[7, 15 - yOff], [4, 18], [7, 21]], f % 2 === 1);
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const alt = f % 2;
        drawBoltSegment(b, [[24, 8], [28, 12 + alt], [23, 17], [27, 22]], alt === 0);
        drawBoltSegment(b, [[7, 8], [3, 13 - alt], [8, 18], [4, 23]], alt === 1);
        drawBoltSegment(b, [[11 + alt, 4], [15, 2], [19 - alt, 4]], false);
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const alt = f % 2;
        drawBoltSegment(b, [[23, 7], [29, 11], [24, 16], [28, 22], [23, 27]], alt === 0);
        drawBoltSegment(b, [[8, 7], [2, 12], [7, 17], [3, 23], [8, 27]], alt === 1);
        drawBoltSegment(b, [[10, 5 - alt], [14, 2], [17, 5], [21, 2 + alt]], true);
        drawBoltSegment(b, [[10, 27], [15, 29 - alt], [21, 27]], false);
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const s = f % 2;
        drawBoltSegment(b, [[23, 6], [30, 10 + s], [23, 15], [29, 21], [22, 28]], s === 0, true);
        drawBoltSegment(b, [[8, 6], [1, 11 - s], [8, 16], [2, 22], [9, 28]], s === 1, true);
        drawBoltSegment(b, [[9, 4], [13, 1], [16, 5], [20, 1], [23, 5]], true, true);
        drawBoltSegment(b, [[9, 28], [13, 30], [16, 26], [20, 30], [23, 28]], s === 0);
        drawStar(b, 4 + s, 5, "sm", "M");
        drawStar(b, 27 - s, 5, "sm", "G");
        return b;
      })
    ]
  });

  // -----------------------------------------------------------------------
  // 7. 07_anger_stress (压力/青筋 5 级：压力线 -> 小井字 -> 大青筋 -> 喷怒气 -> 狂暴炸裂)
  // -----------------------------------------------------------------------
  families.push({
    id: "07_anger_stress",
    short: "anger",
    title: "压力暴躁（5 级渐强）",
    keepFaceClear: true,
    levelTitles: ["Lv1 小压力线", "Lv2 小红井字", "Lv3 跳动大青筋", "Lv4 青筋+喷怒气", "Lv5 狂暴炸裂"],
    levels: [
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const dx = f % 2;
        for (let i = 0; i < 4; i++) {
          setPixel(b, 23 + dx, 7 + i, ANGER.B);
          setPixel(b, 26 + dx, 8 + i, ANGER.L);
        }
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        drawAngerVein(b, 22 + (f % 2), 6 - Math.floor(f / 2), "sm");
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        drawAngerVein(b, 21, 5, f % 2 === 0 ? "lg" : "sm");
        if (f % 2 === 1) {
          setPixel(b, 28, 3, ANGER.R);
          setPixel(b, 29, 2, ANGER.O);
        }
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const s = f % 2;
        drawAngerVein(b, 21, 4 + s, "lg");
        // Angry huff puff on left
        drawSteamPuff(b, 6 - s, 17, 2.2, true);
        drawSteamPuff(b, 3, 14 - s, 1.5, true);
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const s = f % 2;
        drawAngerVein(b, 21, 3 + s, "lg");
        drawAngerVein(b, 3, 5 + (1 - s), "sm");
        drawSteamPuff(b, 5 - s, 18, 2.5, true);
        drawSteamPuff(b, 26 + s, 18, 2.5, true);
        // Red impact/exclamation burst spikes
        for (const [bx, by, dir] of [[3, 12, -1], [28, 12, 1]]) {
          for (let k = 0; k < 4; k++) {
            setPixel(b, bx + dir * (k % 2), by - k, ANGER.O);
            setPixel(b, bx + dir * ((k % 2) + 1), by - k, ANGER.R);
          }
        }
        return b;
      })
    ]
  });

  // -----------------------------------------------------------------------
  // 8. 08_happy_sparkle (开心充能氛围 5 级：微星 -> 双星 -> 音符 -> 爱心 -> 满血欢庆)
  // -----------------------------------------------------------------------
  families.push({
    id: "08_happy_sparkle",
    short: "happy",
    title: "开心闪耀（5 级渐强）",
    keepFaceClear: true,
    levelTitles: ["Lv1 单星微闪", "Lv2 双星轻闪", "Lv3 轻快音符", "Lv4 粉红爱心", "Lv5 满血大欢庆"],
    levels: [
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        drawStar(b, 24, 9 - (f % 2), f % 2 === 0 ? "sm" : "xs", "G");
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        drawStar(b, 24, 9 - (f % 2), f % 2 === 0 ? "md" : "sm", "G");
        drawStar(b, 6, 12 - ((f + 1) % 2), f % 2 === 1 ? "sm" : "xs", "M");
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const hop = [0, -1, -2, -1][f];
        drawMusicNote(b, 22, 5 + hop);
        drawStar(b, 6, 10 + (f % 2), f % 2 === 0 ? "md" : "sm", "G");
        drawStar(b, 8, 22 - (f % 2), "xs", "M");
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const hop = f % 2;
        drawHeart(b, 22, 7 - hop, false);
        drawHeart(b, 3, 13 + hop, true);
        drawStar(b, 25, 20 - hop, "sm", "G");
        drawStar(b, 7, 6 + hop, "sm", "M");
        return b;
      }),
      [0, 1, 2, 3].map((f) => {
        const b = createRgba(MASTER, MASTER);
        const s = f % 2;
        drawHeart(b, 22, 6 - s, false);
        drawHeart(b, 2, 12 + s, false);
        drawMusicNote(b, 21, 18 - s);
        drawStar(b, 6, 5 + s, "md", "G");
        drawStar(b, 16 + (s ? 1 : -1), 4, "sm", "M");
        drawStar(b, 6, 23 - s, "sm", "G");
        drawStar(b, 27, 15 + s, "xs", "M");
        return b;
      })
    ]
  });

  return families;
}

// =========================================================================
// HELPERS: SPRITESHEETS, PREVIEWS & VALIDATION
// =========================================================================

function blit(dst, src, offX, offY) {
  for (let y = 0; y < src.height; y++) {
    for (let x = 0; x < src.width; x++) {
      const px = getPixel(src, x, y);
      if (px[3] === 0) continue;
      setPixel(dst, offX + x, offY + y, px);
    }
  }
}

function buildSpriteSheet(rowsOfFrames) {
  const cols = rowsOfFrames[0].length;
  const rows = rowsOfFrames.length;
  const sheet = createRgba(cols * OUTPUT, rows * OUTPUT);
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      blit(sheet, rowsOfFrames[r][c], c * OUTPUT, r * OUTPUT);
    }
  }
  return sheet;
}

function buildPreviewGrid(rowsOfFrames, drawCenterGuide = true) {
  const rows = rowsOfFrames.length;
  const cols = rowsOfFrames[0].length;
  const pad = 4;
  const cell = OUTPUT;
  const w = cols * cell + (cols + 1) * pad;
  const h = rows * cell + (rows + 1) * pad;
  const out = createRgba(w, h);

  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      setPixel(out, x, y, [22, 26, 38, 255]);
    }
  }

  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const ox = pad + c * (cell + pad);
      const oy = pad + r * (cell + pad);
      for (let py = 0; py < cell; py++) {
        for (let px = 0; px < cell; px++) {
          const even = ((Math.floor(px / 8) + Math.floor(py / 8)) & 1) === 0;
          let bg = even ? [44, 50, 68, 255] : [36, 42, 58, 255];
          // Faint dashed silhouette reference circle ONLY on preview sheet backdrop
          if (drawCenterGuide) {
            const dist = Math.hypot(px - 31.5, py - 35.5);
            if (Math.abs(dist - 15.0) < 0.75 && ((px + py) & 3) < 2) {
              bg = [76, 86, 114, 255];
            }
          }
          setPixel(out, ox + px, oy + py, bg);
        }
      }

      const sp = rowsOfFrames[r][c];
      for (let py = 0; py < cell; py++) {
        for (let px = 0; px < cell; px++) {
          const spx = getPixel(sp, px, py);
          if (spx[3] === 0) continue;
          if (spx[3] === 255) {
            setPixel(out, ox + px, oy + py, spx);
          } else {
            const bg = getPixel(out, ox + px, oy + py);
            const a = spx[3] / 255;
            setPixel(out, ox + px, oy + py, [
              Math.round(spx[0] * a + bg[0] * (1 - a)),
              Math.round(spx[1] * a + bg[1] * (1 - a)),
              Math.round(spx[2] * a + bg[2] * (1 - a)),
              255
            ]);
          }
        }
      }
    }
  }
  return out;
}

function buffersEqual(a, b) {
  if (a.width !== b.width || a.height !== b.height || a.data.length !== b.data.length) return false;
  for (let i = 0; i < a.data.length; i++) {
    if (a.data[i] !== b.data[i]) return false;
  }
  return true;
}

function countOpaque(buf) {
  let n = 0;
  for (let i = 3; i < buf.data.length; i += 4) {
    if (buf.data[i] > 0) n++;
  }
  return n;
}

function writeAndVerifyPng(filePath, buf, expectedW, expectedH, requireTransparency = true) {
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  const pngBytes = encodeRgbaPng(buf);
  fs.writeFileSync(filePath, pngBytes);

  const raw = fs.readFileSync(filePath);
  const sig = [137, 80, 78, 71, 13, 10, 26, 10];
  for (let i = 0; i < 8; i++) {
    if (raw[i] !== sig[i]) throw new Error(`Invalid PNG signature: ${filePath}`);
  }
  const w = raw.readUInt32BE(16);
  const h = raw.readUInt32BE(20);
  const bd = raw[24];
  const ct = raw[25];
  if (w !== expectedW || h !== expectedH || bd !== 8 || ct !== 6) {
    throw new Error(`Invalid IHDR in ${filePath}: ${w}x${h} bd=${bd} ct=${ct}`);
  }
  const opaque = countOpaque(buf);
  const total = buf.width * buf.height;
  if (opaque === 0) throw new Error(`Empty image: ${filePath}`);
  if (requireTransparency && opaque >= total) {
    throw new Error(`No transparent background pixels: ${filePath}`);
  }
}

function main() {
  const families = buildAllFamilies();
  let totalPngs = 0;
  const overviewRows = [];
  const stats = [];

  for (const fam of families) {
    const famRows64 = [];
    const levelAvgOpaque = [];

    for (let lvIdx = 0; lvIdx < 5; lvIdx++) {
      const lvNum = lvIdx + 1;
      const frames32 = fam.levels[lvIdx];
      if (frames32.length !== 4) {
        throw new Error(`${fam.id} lv${lvNum} must have 4 frames`);
      }

      // Face safe-zone check for surround effects
      if (fam.keepFaceClear) {
        for (let fIdx = 0; fIdx < 4; fIdx++) {
          const f32 = frames32[fIdx];
          for (let y = FACE_SAFE_ZONE.yMin; y <= FACE_SAFE_ZONE.yMax; y++) {
            for (let x = FACE_SAFE_ZONE.xMin; x <= FACE_SAFE_ZONE.xMax; x++) {
              const px = getPixel(f32, x, y);
              if (px[3] > 0) {
                throw new Error(
                  `Center face zone violated in ${fam.id} lv${lvNum} frame ${fIdx + 1} at (${x}, ${y})`
                );
              }
            }
          }
        }
      }

      const frames64 = frames32.map((f32) => scaleNearest(f32, OUTPUT));
      for (let i = 0; i < frames64.length; i++) {
        const next = (i + 1) % frames64.length;
        if (buffersEqual(frames64[i], frames64[next])) {
          throw new Error(`Duplicate consecutive frames in ${fam.id} lv${lvNum}: ${i} vs ${next}`);
        }
      }

      const avgOpq = frames32.reduce((sum, f) => sum + countOpaque(f), 0) / frames32.length;
      levelAvgOpaque.push(avgOpq);

      frames64.forEach((f64, fIdx) => {
        const fname = `${fam.short}_lv${lvNum}_${String(fIdx + 1).padStart(2, "0")}.png`;
        const fpath = path.join(outRoot, fam.id, `lv${lvNum}`, fname);
        writeAndVerifyPng(fpath, f64, OUTPUT, OUTPUT, true);
        totalPngs++;
      });

      const sheet4x1 = buildSpriteSheet([frames64]);
      writeAndVerifyPng(
        path.join(outRoot, "spritesheets", `${fam.id}_lv${lvNum}_4x1.png`),
        sheet4x1,
        OUTPUT * 4,
        OUTPUT,
        true
      );
      totalPngs++;

      famRows64.push(frames64);
    }

    // Verify strictly increasing intensity across Lv1 -> Lv5
    for (let i = 1; i < levelAvgOpaque.length; i++) {
      if (levelAvgOpaque[i] <= levelAvgOpaque[i - 1]) {
        throw new Error(
          `Expected increasing intensity for ${fam.id}: lv${i}=${levelAvgOpaque[i - 1].toFixed(1)} vs lv${i + 1}=${levelAvgOpaque[i].toFixed(1)}`
        );
      }
    }

    // Combined 4x5 multi-level SpriteSheet
    const sheet4x5 = buildSpriteSheet(famRows64);
    writeAndVerifyPng(
      path.join(outRoot, "spritesheets", `${fam.id}_all_5levels_4x5.png`),
      sheet4x5,
      OUTPUT * 4,
      OUTPUT * 5,
      true
    );
    totalPngs++;

    // Per-family 5-level preview (5 rows x 4 frames)
    const famPreview = buildPreviewGrid(famRows64, true);
    writeAndVerifyPng(
      path.join(outRoot, "previews", `${fam.id}_5levels_preview.png`),
      famPreview,
      famPreview.width,
      famPreview.height,
      false
    );
    totalPngs++;

    // Overview row: frame 2 (index 1) of each level Lv1..Lv5
    overviewRows.push(famRows64.map((row) => row[1]));
    stats.push({
      id: fam.id,
      title: fam.title,
      avgOpaquePixels32: levelAvgOpaque.map((v) => Math.round(v))
    });
  }

  const overview = buildPreviewGrid(overviewRows, true);
  writeAndVerifyPng(
    path.join(outRoot, "_preview_overview_all.png"),
    overview,
    overview.width,
    overview.height,
    false
  );
  totalPngs++;

  console.log(
    JSON.stringify(
      {
        outRoot,
        familiesCount: families.length,
        totalPngs,
        overviewDims: `${overview.width}x${overview.height}`,
        stats
      },
      null,
      2
    )
  );
}

main();
