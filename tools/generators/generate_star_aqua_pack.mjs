import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { createRgba, getPixel, setPixel } from "../../studio/src/core/builtinProps.ts";
import { encodeRgbaPng } from "../../studio/src/core/pngEncoder.ts";
import { computeRatio } from "../../studio/src/core/resolverPreview.ts";
import { ScenePreviewEngine } from "../../studio/src/core/sceneCompositor.ts";
import { bakeFallbackTrayFromScene } from "../../studio/src/core/sceneTypes.ts";
import { buildStarAquaSceneTemplate } from "../../studio/src/core/starAquaScene.ts";
import { getPresetById, STANDARD_METRICS } from "../../studio/src/core/types.ts";
import { buildPackV2Zip } from "../../studio/src/core/zipExporter.ts";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..", "..");

const PACK_ID = "sprite_aqua_star";
const packOutDir = path.join(repoRoot, "assets", "packs", PACK_ID);

function makeSnap(vals) {
  const snap = {};
  for (const m of STANDARD_METRICS) {
    const v = vals[m.key] ?? m.defaultVal;
    const avail = vals[m.key] !== undefined ? true : m.defaultAvailable;
    snap[m.key] = {
      value: v,
      ratio: computeRatio(m.key, v),
      unit: m.unit,
      available: avail
    };
  }
  return snap;
}

function drawCell(dst, src, ox, oy, cellPx, scale) {
  // Checkerboard background inside cell
  for (let py = 0; py < cellPx; py++) {
    for (let px = 0; px < cellPx; px++) {
      const even = ((Math.floor(px / 8) + Math.floor(py / 8)) & 1) === 0;
      setPixel(dst, ox + px, oy + py, even ? [44, 52, 70, 255] : [34, 42, 58, 255]);
    }
  }
  const padX = Math.floor((cellPx - src.width * scale) / 2);
  const padY = Math.floor((cellPx - src.height * scale) / 2);
  for (let y = 0; y < src.height; y++) {
    for (let x = 0; x < src.width; x++) {
      const spx = getPixel(src, x, y);
      if (spx[3] === 0) continue;
      for (let sy = 0; sy < scale; sy++) {
        for (let sx = 0; sx < scale; sx++) {
          const dx = ox + padX + x * scale + sx;
          const dy = oy + padY + y * scale + sy;
          if (spx[3] === 255) {
            setPixel(dst, dx, dy, spx);
          } else {
            const bg = getPixel(dst, dx, dy);
            const a = spx[3] / 255;
            setPixel(dst, dx, dy, [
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
}

function buildPreviewSheet(tpl) {
  const cellPx = 128; // 64x64 * 2
  const pad = 6;
  const cols = 6;
  const rows = 3;
  const out = createRgba(cols * cellPx + (cols + 1) * pad, rows * cellPx + (rows + 1) * pad);
  for (let y = 0; y < out.height; y++) {
    for (let x = 0; x < out.width; x++) {
      setPixel(out, x, y, [18, 24, 36, 255]);
    }
  }

  // Row 1: 6 telemetry states (0%, 20%, 45%, 65%, 82%, 96% mem; rising CPU & temp)
  const states = [
    { "cpu.usage": 10, "mem.usage": 5, "temp.cpu": 36, "fan.cpu": 800 },
    { "cpu.usage": 25, "mem.usage": 24, "temp.cpu": 46, "fan.cpu": 1400 },
    { "cpu.usage": 48, "mem.usage": 48, "temp.cpu": 58, "fan.cpu": 2100 },
    { "cpu.usage": 68, "mem.usage": 66, "temp.cpu": 68, "fan.cpu": 2800 },
    { "cpu.usage": 84, "mem.usage": 84, "temp.cpu": 78, "fan.cpu": 3500 },
    { "cpu.usage": 96, "mem.usage": 96, "temp.cpu": 88, "fan.cpu": 4000 }
  ];
  const engine = new ScenePreviewEngine();
  states.forEach((st, idx) => {
    const rendered = engine.render(tpl.def, tpl.layerFrames, makeSnap(st), idx * 140);
    drawCell(out, rendered.canvas, pad + idx * (cellPx + pad), pad, cellPx, 2);
  });

  // Row 2: 6 consecutive rotation frames of hero_star (0°..150°)
  const heroFrames = tpl.layerFrames.get("hero_star");
  for (let c = 0; c < 6; c++) {
    drawCell(out, heroFrames[c].rgba, pad + c * (cellPx + pad), pad + (cellPx + pad), cellPx, 2);
  }

  // Row 3: 4 rotation frames of prop_pinwheel (3x scaled) + 2 consecutive waterline frames at 50%
  const pinFrames = tpl.layerFrames.get("prop_pinwheel");
  for (let c = 0; c < 4; c++) {
    drawCell(out, pinFrames[c].rgba, pad + c * (cellPx + pad), pad + 2 * (cellPx + pad), cellPx, 3);
  }
  const waterFrames = tpl.layerFrames.get("waterline");
  drawCell(out, waterFrames[20].rgba, pad + 4 * (cellPx + pad), pad + 2 * (cellPx + pad), cellPx, 2);
  drawCell(out, waterFrames[22].rgba, pad + 5 * (cellPx + pad), pad + 2 * (cellPx + pad), cellPx, 2);

  return out;
}

function main() {
  const tpl = buildStarAquaSceneTemplate();
  const bakedTray = bakeFallbackTrayFromScene(tpl);
  const built = buildPackV2Zip(
    {
      id: PACK_ID,
      name: "PulseSprite Aqua Star (星核水境)",
      author: "PulseSprite Official",
      macosTemplate: false
    },
    bakedTray,
    getPresetById("daily_balanced"),
    { def: tpl.def, layerFrames: tpl.layerFrames }
  );

  if (fs.existsSync(packOutDir)) {
    fs.rmSync(packOutDir, { recursive: true, force: true });
  }

  const prefix = `${PACK_ID}/`;
  let fileCount = 0;
  for (const [relPath, bytes] of built.files.entries()) {
    const cleanRel = relPath.startsWith(prefix) ? relPath.slice(prefix.length) : relPath;
    const dstPath = path.join(packOutDir, cleanRel);
    fs.mkdirSync(path.dirname(dstPath), { recursive: true });
    fs.writeFileSync(dstPath, bytes);
    fileCount++;
  }

  const previewArgIdx = process.argv.indexOf("--preview");
  let previewOutPath = null;
  if (previewArgIdx !== -1) {
    const nextArg = process.argv[previewArgIdx + 1];
    previewOutPath =
      nextArg && !nextArg.startsWith("-")
        ? path.resolve(nextArg)
        : path.join(os.tmpdir(), "star_aqua_preview.png");
    const preview = buildPreviewSheet(tpl);
    fs.mkdirSync(path.dirname(previewOutPath), { recursive: true });
    fs.writeFileSync(previewOutPath, encodeRgbaPng(preview));
  }

  console.log(
    JSON.stringify(
      {
        packOutDir,
        fileCount,
        previewOutPath,
        layers: tpl.def.layers.map((l) => ({
          id: l.id,
          frames: l.frames.length,
          metric: l.metric,
          fallback: l.fallback,
          playback: l.playback,
          tint_metric: l.tint_metric,
          tint_palette: l.tint_palette
        }))
      },
      null,
      2
    )
  );
}

main();
