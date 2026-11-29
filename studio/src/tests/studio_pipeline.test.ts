import assert from "node:assert/strict";
import { describe, it } from "node:test";

import {
  cropTightUnion,
  decimateFrames,
  decodeGif,
  extractApngFrames,
  inspectSpriteSheetCells,
  sliceSpriteSheet,
  sliceSpriteSheetCells,
  type DecodedFrame
} from "../core/animDecoder.ts";
import {
  BUILTIN_PROP_CATALOG,
  applyMoodTint,
  createRgba,
  getLv0StarterTemplates,
  getPixel,
  renderBuiltinPropFrames,
  setPixel
} from "../core/builtinProps.ts";
import { crc32, encodeRgbaPng } from "../core/pngEncoder.ts";
import { applyTrayFill, compositeTrayCombo } from "../core/previewCompositor.ts";
import {
  PreviewResolver,
  computeRatio,
  effectiveFrameDelayMs,
  type SimSnapshotMap
} from "../core/resolverPreview.ts";
import {
  applyCustomTintStopsTs,
  applyPaletteTintTs,
  ScenePreviewEngine
} from "../core/sceneCompositor.ts";
import {
  bakeFallbackTrayFromScene,
  createBlankSceneDef,
  getStarterSceneTemplates
} from "../core/sceneTypes.ts";
import {
  DEFAULT_REVIVAL_OPTIONS,
  bakePixelSafeTrayStates,
  preprocessSingleImage
} from "../core/singleImageRevival.ts";
import { TRAY_STATES, getPresetById, type RgbaBuffer } from "../core/types.ts";
import { buildPackV2Zip } from "../core/zipExporter.ts";
import { importPackV2Zip } from "../core/zipImporter.ts";
import {
  MESSAGES,
  builtinAssetName,
  getLang,
  localizeResolverDesc,
  localizeRevivalWarning,
  metricLabel,
  presetName,
  propLabel,
  sceneTemplateName,
  setLang,
  t,
  tintPaletteLabel
} from "../i18n.ts";

function makeSnapshot(overrides: Record<string, { value: number; available?: boolean }> = {}): SimSnapshotMap {
  const base: Record<string, { value: number; available: boolean }> = {
    "cpu.usage": { value: 20, available: true },
    "gpu.usage": { value: 15, available: true },
    "mem.usage": { value: 50, available: true },
    "disk.usage": { value: 5, available: true },
    "net.speed": { value: 3, available: true },
    "temp.cpu": { value: 52, available: true },
    "temp.gpu": { value: 48, available: false },
    "fan.cpu": { value: 1400, available: false },
    "fan.sys": { value: 1000, available: false },
    "battery.level": { value: 85, available: false }
  };
  for (const [k, v] of Object.entries(overrides)) {
    base[k] = { value: v.value, available: v.available ?? true };
  }
  const snap: SimSnapshotMap = {};
  for (const [k, v] of Object.entries(base)) {
    snap[k] = {
      value: v.value,
      ratio: computeRatio(k, v.value),
      unit: k.startsWith("temp") ? "°C" : k.startsWith("fan.") ? "rpm" : "%",
      available: v.available
    };
  }
  return snap;
}

function makeSolidBgMascot(w: number, h: number): RgbaBuffer {
  const img = createRgba(w, h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      setPixel(img, x, y, [245, 248, 252, 255]);
    }
  }
  const x0 = Math.floor(w * 0.2);
  const x1 = Math.floor(w * 0.8);
  const y0 = Math.floor(h * 0.15);
  const y1 = Math.floor(h * 0.9);
  for (let y = y0; y <= y1; y++) {
    for (let x = x0; x <= x1; x++) {
      const border = x <= x0 + 2 || x >= x1 - 2 || y <= y0 + 2 || y >= y1 - 2;
      setPixel(img, x, y, border ? [18, 22, 36, 255] : [48, 210, 200, 255]);
    }
  }
  return img;
}

function buildMinimalGif89a2Frames(): Uint8Array {
  // 2x2 GIF89a with 2-color GCT (idx 0 = red, idx 1 = green), 2 frames using LZW minCodeSize=2
  // Code 4 = clear, 0 = px0, 1 = px1, 5 = EOI -> 3-bit codes:
  // Frame 1 indices: [0, 1, 0, 1] -> codes [4, 0, 1, 0, 1, 5]
  // Bit-packed LSB-first (3 bits each): 100 | 000 | 001 | 000 | 001 | 101 =>
  // b0 = 0b01_000_100 = 0x44, b1 = 0b00_000_001? Wait:
  // bits: [100] [000] [001] [000] [001] [101]
  // byte0 (bits 0..7): 100 (0..2) + 000 (3..5) + 01 (6..7 of 001) = 0b01_000_100 = 0x44
  // byte1 (bits 8..15): 0 (bit8 of 001) + 000 (9..11) + 001 (12..14) + 1 (15 of 101) = 0b1_001_000_0 = 0x90
  // byte2 (bits 16..17): 10 (rest of 101) = 0x02
  const bytes: number[] = [
    // Header "GIF89a"
    0x47, 0x49, 0x46, 0x38, 0x39, 0x61,
    // LSD: 2x2, packed=0x80 (GCT=1, size=2^(0+1)=2 colors), bg=0, aspect=0
    0x02, 0x00, 0x02, 0x00, 0x80, 0x00, 0x00,
    // GCT: color 0 (255,0,0), color 1 (0,255,0)
    0xff, 0x00, 0x00,
    0x00, 0xff, 0x00,
    // GCE frame 1: delay = 20 (200ms)
    0x21, 0xf9, 0x04, 0x04, 0x14, 0x00, 0x00, 0x00,
    // Image Descriptor 1: 2x2
    0x2c, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x02, 0x00, 0x00,
    0x02, 0x03, 0x44, 0x90, 0x02, 0x00,
    // GCE frame 2: delay = 30 (300ms)
    0x21, 0xf9, 0x04, 0x04, 0x1e, 0x00, 0x00, 0x00,
    // Image Descriptor 2: 2x2 (indices [1, 0, 1, 0])
    // codes [4, 1, 0, 1, 0, 5]:
    // b0: 100 + 001 + 00 = 0b00_001_100 = 0x0c
    // b1: 0 + 001 + 000 + 1 = 0b1_000_001_0 = 0x82
    // b2: 10 = 0x02
    0x2c, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x02, 0x00, 0x00,
    0x02, 0x03, 0x0c, 0x82, 0x02, 0x00,
    // Trailer
    0x3b
  ];
  return new Uint8Array(bytes);
}

function makePngChunkBytes(type: string, data: Uint8Array): Uint8Array {
  const out = new Uint8Array(12 + data.length);
  const dv = new DataView(out.buffer);
  dv.setUint32(0, data.length, false);
  for (let i = 0; i < 4; i++) out[4 + i] = type.charCodeAt(i);
  out.set(data, 8);
  dv.setUint32(8 + data.length, crc32(out.subarray(4, 8 + data.length)), false);
  return out;
}

function buildMinimalApng2Frames(): Uint8Array {
  const img = createRgba(2, 2);
  setPixel(img, 0, 0, [255, 0, 0, 255]);
  const png1 = encodeRgbaPng(img);
  // Extract IHDR payload (13 bytes at offset 16) and IDAT payload
  const ihdrPayload = png1.slice(16, 29);
  const idatLen = new DataView(png1.buffer, png1.byteOffset).getUint32(33, false);
  const idatPayload = png1.slice(41, 41 + idatLen);

  const fctl = (seq: number, delayNum: number): Uint8Array => {
    const b = new Uint8Array(26);
    const dv = new DataView(b.buffer);
    dv.setUint32(0, seq, false);
    dv.setUint32(4, 2, false);
    dv.setUint32(8, 2, false);
    dv.setUint32(12, 0, false);
    dv.setUint32(16, 0, false);
    dv.setUint16(20, delayNum, false);
    dv.setUint16(22, 100, false);
    b[24] = 0;
    b[25] = 0;
    return makePngChunkBytes("fcTL", b);
  };

  const fdatPayload = new Uint8Array(4 + idatPayload.length);
  new DataView(fdatPayload.buffer).setUint32(0, 2, false);
  fdatPayload.set(idatPayload, 4);

  const actl = new Uint8Array(8);
  new DataView(actl.buffer).setUint32(0, 2, false);

  const parts = [
    png1.slice(0, 8),
    makePngChunkBytes("IHDR", ihdrPayload),
    makePngChunkBytes("acTL", actl),
    fctl(0, 20),
    makePngChunkBytes("IDAT", idatPayload),
    fctl(1, 35),
    makePngChunkBytes("fdAT", fdatPayload),
    makePngChunkBytes("IEND", new Uint8Array(0))
  ];
  const total = parts.reduce((a, b) => a + b.length, 0);
  const out = new Uint8Array(total);
  let off = 0;
  for (const p of parts) {
    out.set(p, off);
    off += p.length;
  }
  return out;
}

describe("PulseSprite Studio core pipeline", () => {
  it("provides 3 Lv0 templates and 8 P7 safe-zone builtin props", () => {
    const tpls = getLv0StarterTemplates();
    assert.equal(tpls.length, 3);
    for (const tpl of tpls) {
      assert.equal(tpl.base16.width, 16);
      assert.equal(tpl.base16.height, 16);
      let opaque = 0;
      for (let i = 3; i < tpl.base16.data.length; i += 4) {
        if (tpl.base16.data[i] > 0) opaque++;
      }
      assert.ok(opaque > 40, `template ${tpl.id} should have visible pixels`);
    }

    assert.equal(BUILTIN_PROP_CATALOG.length, 8);
    for (const info of BUILTIN_PROP_CATALOG) {
      if (info.id === "builtin:none") {
        assert.equal(renderBuiltinPropFrames(info.id, 16).length, 0);
        continue;
      }
      const f16 = renderBuiltinPropFrames(info.id, 16);
      const f24 = renderBuiltinPropFrames(info.id, 24);
      const f32 = renderBuiltinPropFrames(info.id, 32);
      assert.ok(f16.length >= 1);
      assert.equal(f24[0].width, 24);
      assert.equal(f32[0].width, 32);

      // P7 safe zone in 16x16: x in 4..15, y in 3..15
      for (const frame of f16) {
        for (let y = 0; y < 16; y++) {
          for (let x = 0; x < 16; x++) {
            const px = getPixel(frame, x, y);
            if (px[3] > 0) {
              assert.ok(x >= 4 && x <= 15 && y >= 3 && y <= 15, `${info.id} pixel out of safe zone (${x},${y})`);
            }
          }
        }
      }
    }

    // Mood tint strictly preserves dark outline pixels
    const sample = createRgba(4, 4);
    setPixel(sample, 0, 0, [16, 18, 28, 255]);
    setPixel(sample, 1, 1, [44, 218, 210, 255]);
    const hot = applyMoodTint(sample, "hot");
    assert.deepEqual(getPixel(hot, 0, 0), [16, 18, 28, 255]);
    assert.ok(getPixel(hot, 1, 1)[0] > 100);
  });

  it("revives single images safely, preserves transparent-PNG outlines, and bakes 14 crisp frames", () => {
    // 1. Solid background removal + foot anchor + outline
    const solid = makeSolidBgMascot(128, 128);
    const rev = preprocessSingleImage(solid, DEFAULT_REVIVAL_OPTIONS);
    assert.equal(rev.base16.width, 16);
    assert.equal(rev.base16.height, 16);
    assert.equal(rev.warning, null);
    assert.ok(rev.opaqueRatio >= 0.22);

    // 2. Transparent PNG with dark outline MUST NOT be eaten by floodfill
    const tpl = getLv0StarterTemplates()[0].base16;
    const revTransparent = preprocessSingleImage(tpl, {
      ...DEFAULT_REVIVAL_OPTIONS,
      bgMode: "floodfill",
      addOutline: false
    });
    // Top outline row at y=1 in water_drop must remain intact
    let darkPixels = 0;
    for (let y = 0; y < 16; y++) {
      for (let x = 0; x < 16; x++) {
        const px = getPixel(revTransparent.base16, x, y);
        if (px[3] === 255 && px[0] < 64 && px[1] < 64 && px[2] < 64) {
          darkPixels++;
        }
      }
    }
    assert.ok(darkPixels >= 20, `expected dark outline preserved on transparent PNG, got ${darkPixels}`);

    // 3. Badge clip modes
    const badgeC = preprocessSingleImage(solid, { ...DEFAULT_REVIVAL_OPTIONS, bgMode: "badge_circle" });
    const badgeR = preprocessSingleImage(solid, { ...DEFAULT_REVIVAL_OPTIONS, bgMode: "badge_rounded" });
    assert.equal(getPixel(badgeC.base16, 0, 0)[3], 0);
    assert.ok(badgeR.opaqueRatio > 0.3);

    // 4. Low opaque ratio warning (wide sparse bounding box stays < 22% after normalization)
    const sparse = createRgba(32, 32);
    for (let x = 0; x < 32; x++) {
      setPixel(sparse, x, 0, [255, 80, 80, 255]);
    }
    setPixel(sparse, 0, 31, [255, 80, 80, 255]);
    const tinyRes = preprocessSingleImage(sparse, {
      bgMode: "none",
      tolerance: 34,
      addOutline: false,
      scalingMode: "nearest"
    });
    assert.ok(tinyRes.opaqueRatio < 0.22, `expected opaqueRatio < 0.22, got ${tinyRes.opaqueRatio}`);
    assert.ok(tinyRes.warning !== null);

    // 5. Pixel-safe baker produces 5 states totaling 14 frames without muddy semi-transparent pixels
    const baked = bakePixelSafeTrayStates(rev.base16);
    let total = 0;
    for (const st of TRAY_STATES) {
      total += baked[st].length;
      for (const frame of baked[st]) {
        assert.equal(frame.img16.width, 16);
        assert.equal(frame.img24.width, 24);
        assert.equal(frame.img32.width, 32);
        for (let i = 3; i < frame.img16.data.length; i += 4) {
          const a = frame.img16.data[i];
          assert.ok(a === 0 || a === 255, `16px baked frame must have crisp alpha, got ${a}`);
        }
      }
    }
    assert.equal(total, 14);
  });

  it("decodes GIF, extracts APNG frames, slices sprite sheets, and decimates with union crop", () => {
    const gifFrames = decodeGif(buildMinimalGif89a2Frames());
    assert.equal(gifFrames.length, 2);
    assert.equal(gifFrames[0].ms, 200);
    assert.equal(gifFrames[1].ms, 300);
    assert.deepEqual(getPixel(gifFrames[0].image, 0, 0), [255, 0, 0, 255]);
    assert.deepEqual(getPixel(gifFrames[1].image, 0, 0), [0, 255, 0, 255]);

    const apng = extractApngFrames(buildMinimalApng2Frames());
    assert.equal(apng.canvasWidth, 2);
    assert.equal(apng.canvasHeight, 2);
    assert.equal(apng.frames.length, 2);
    assert.equal(apng.frames[0].ms, 200);
    assert.equal(apng.frames[1].ms, 350);

    // Sprite sheet 2x2 of 16x16 cells
    const sheet = createRgba(32, 32);
    setPixel(sheet, 2, 2, [255, 0, 0, 255]);
    setPixel(sheet, 18, 2, [0, 255, 0, 255]);
    setPixel(sheet, 2, 18, [0, 0, 255, 255]);
    // cell (1,1) stays transparent -> skipped
    const sliced = sliceSpriteSheet(sheet, 2, 2, 260);
    assert.equal(sliced.length, 3);
    assert.equal(sliced[0].ms, 260);

    // Union crop preserves relative position across frames
    const fA = createRgba(16, 16);
    const fB = createRgba(16, 16);
    setPixel(fA, 4, 4, [255, 0, 0, 255]);
    setPixel(fB, 6, 4, [0, 255, 0, 255]);
    const union = cropTightUnion([fA, fB]);
    assert.equal(union[0].width, 3);
    assert.equal(union[0].height, 1);
    assert.deepEqual(getPixel(union[0], 0, 0), [255, 0, 0, 255]);
    assert.deepEqual(getPixel(union[1], 2, 0), [0, 255, 0, 255]);

    // Decimate 10 frames down to <= 4 frames with >= 250ms per frame
    const tenFrames: DecodedFrame[] = Array.from({ length: 10 }, (_, idx) => ({
      image: idx % 2 === 0 ? fA : fB,
      ms: 100
    }));
    const decimated = decimateFrames(tenFrames, 4, true);
    assert.equal(decimated.length, 4);
    for (const d of decimated) {
      assert.equal(d.image.width, 16);
      assert.ok(d.ms >= 250);
    }
  });

  it("enforces 3-channel evaluation, fan.cpu fill range, deadband, fallback, 4fps cap, and backdrop/body fill compositor", () => {
    const profile = getPresetById("gaming_ai");
    const resolver = new PreviewResolver(profile);

    // 1. High temp & fan do not preempt; fan.cpu [800, 3500] maps 2150 -> level 4 (50%), single user color #a78bfa
    const hotSnap = makeSnapshot({
      "cpu.usage": { value: 60, available: true },
      "gpu.usage": { value: 20, available: true },
      "temp.gpu": { value: 85, available: true },
      "fan.cpu": { value: 2150, available: true }
    });
    const rHot = resolver.process(hotSnap, 1000);
    assert.equal(rHot.state, "calm");
    assert.equal(rHot.moodTint, "hot");
    assert.equal(rHot.fillStyle, "backdrop");
    assert.equal(rHot.fillLevel, 4);
    assert.equal(rHot.fillColor, "#a78bfa");

    // 2. Fallback when gpu.usage & fan.cpu unavailable -> gpu falls back to cpu.usage, fan falls back to mem.usage
    const noGpuSnap = makeSnapshot({
      "cpu.usage": { value: 78, available: true },
      "gpu.usage": { value: 0, available: false },
      "fan.cpu": { value: 1800, available: false },
      "mem.usage": { value: 75, available: true }
    });
    const fbRes = resolver.process(noGpuSnap, 2000);
    assert.equal(fbRes.state, "intense");
    assert.match(fbRes.statusDesc, /降级->cpu\.usage/);
    assert.match(fbRes.statusDesc, /降级->mem\.usage/);

    // 3. Deadband quantization preserves fill level & visualSwitched === false on pure FPS/tiny jitter changes
    const dbResolver = new PreviewResolver(getPresetById("daily_balanced"));
    const s0 = dbResolver.process(
      makeSnapshot({ "cpu.usage": { value: 12, available: true }, "mem.usage": { value: 50, available: true } }),
      0
    );
    assert.equal(s0.fillLevel, 4);
    assert.equal(s0.visualSwitched, true);

    const sJitter = dbResolver.process(
      makeSnapshot({ "cpu.usage": { value: 24, available: true }, "mem.usage": { value: 57, available: true } }),
      1000
    );
    assert.equal(sJitter.fillLevel, 4);
    assert.equal(sJitter.visualSwitched, false);
    assert.ok(sJitter.targetFps > s0.targetFps);

    // 4. PINNED mode honors pinned_state and pinned_fill_level
    const pinnedProf = getPresetById("quiet_office");
    pinnedProf.tray_mode = "PINNED";
    pinnedProf.pinned_state = "active";
    pinnedProf.pinned_fill_level = 6;
    pinnedProf.tray_bindings.fill_gauge.style = "body";
    const pinnedResolver = new PreviewResolver(pinnedProf);
    const rPin = pinnedResolver.process(makeSnapshot(), 0);
    assert.equal(rPin.state, "active");
    assert.equal(rPin.fillStyle, "body");
    assert.equal(rPin.fillLevel, 6);

    // 5. Anti-flicker <= 4.0 fps ceiling
    const d0 = effectiveFrameDelayMs([1600, 200], 0, 4.0);
    const d1 = effectiveFrameDelayMs([1600, 200], 1, 4.0);
    assert.ok((d0 + d1) / 2 >= 250);

    // 6. Compositor: backdrop animates waves at full 20px size, body preserves dark outlines & creates frosted rim + hollow cavity, hot+hot no double-red
    const baked = bakePixelSafeTrayStates(getLv0StarterTemplates()[0].base16);
    const combo20 = compositeTrayCombo("calm", baked.calm, "warm", "backdrop", 4, "#36d7cf", 20);
    assert.equal(combo20.length, 4);
    assert.equal(combo20[0].image.width, 20);
    assert.equal(combo20[0].image.height, 20);
    assert.ok(combo20[0].image.data.some((v, i) => v !== combo20[2].image.data[i]), "water wave should animate between phases");

    const hotNone = compositeTrayCombo("hot", baked.hot, "hot", "none", 4, "#36d7cf", 16);
    assert.deepEqual(hotNone[0].image.data, baked.hot[0].img16.data);

    const img = createRgba(16, 16);
    for (let y = 2; y <= 13; y++) {
      for (let x = 3; x <= 11; x++) {
        const isOutline = x === 3 || x === 11 || y === 2 || y === 13;
        setPixel(img, x, y, isOutline ? [20, 24, 40, 255] : [44, 218, 210, 255]);
      }
    }
    const bodyFilled = applyTrayFill(img, "body", 4, "#a78bfa");
    const getPx = (x: number, y: number) => {
      const i = (y * 16 + x) * 4;
      return Array.from(bodyFilled.data.slice(i, i + 4));
    };
    assert.deepEqual(getPx(3, 4), [20, 24, 40, 255]);
    const rimPx = getPx(4, 4);
    assert.ok(rimPx[0] > 140 && rimPx[3] >= 160, "unfilled inner rim should be bright frosted white");
    const cavityPx = getPx(7, 5);
    assert.ok(cavityPx[3] < 140, "unfilled deeper cavity should be translucent");
    assert.equal(getPx(7, 11)[3], 255);
    assert.ok(getPx(7, 11)[0] > 140 && getPx(7, 11)[2] > 230);
  });

  it("encodes valid RGBA PNGs and builds 43-entry Stored ZIP Pack v2", () => {
    const tpl = getLv0StarterTemplates()[0].base16;
    const png = encodeRgbaPng(tpl);
    assert.deepEqual(Array.from(png.slice(0, 8)), [137, 80, 78, 71, 13, 10, 26, 10]);
    const iend = new TextDecoder().decode(png.slice(png.length - 8, png.length - 4));
    assert.equal(iend, "IEND");

    const baked = bakePixelSafeTrayStates(tpl);
    const profile = getPresetById("daily_balanced");
    const built = buildPackV2Zip(
      { id: "unit_pack", name: "Unit Pack", author: "Tester", macosTemplate: true },
      baked,
      profile
    );

    // 14 frames * 3 sizes + 1 manifest.json = 43 files
    assert.equal(built.files.size, 43);
    assert.ok(built.files.has("unit_pack/manifest.json"));
    assert.ok(built.files.has("unit_pack/tray/16/base/calm_01.png"));
    assert.ok(built.files.has("unit_pack/tray/24/base/active_04.png"));
    assert.ok(built.files.has("unit_pack/tray/32/base/fan_02.png"));

    const manifest = JSON.parse(built.manifestJson) as {
      schema_version: number;
      id: string;
      tray: { macos_template: boolean; sizes: number[]; states: Record<string, unknown> };
    };
    assert.equal(manifest.schema_version, 2);
    assert.equal(manifest.id, "unit_pack");
    assert.equal(manifest.tray.macos_template, true);
    assert.deepEqual(manifest.tray.sizes, [16, 24, 32]);
    assert.equal(Object.keys(manifest.tray.states).length, 5);

    // Verify ZIP magic PK\x03\x04 and EOCD PK\x05\x06
    assert.deepEqual(Array.from(built.zipBytes.slice(0, 4)), [0x50, 0x4b, 0x03, 0x04]);
    const eocdOff = built.zipBytes.length - 22;
    assert.deepEqual(Array.from(built.zipBytes.slice(eocdOff, eocdOff + 4)), [0x50, 0x4b, 0x05, 0x06]);
    const entryCount = new DataView(built.zipBytes.buffer).getUint16(eocdOff + 10, true);
    assert.equal(entryCount, 43);
  });

  it("renders multi-layer scenes, composite rules, palette tints, and exports scene ZIP packs", () => {
    const tpls = getStarterSceneTemplates();
    assert.equal(tpls.length, 4);
    assert.equal(tpls[0].id, "star_aqua_tank");

    const starTpl = tpls[0];
    assert.ok(
      starTpl.def.layers.some(
        (l) => l.id === "hero_tint" && l.kind === "tint" && l.target_layer_id === "hero_star"
      )
    );
    const starEngine = new ScenePreviewEngine();
    const starLow = starEngine.render(
      starTpl.def,
      starTpl.layerFrames,
      makeSnapshot({
        "cpu.usage": { value: 20, available: true },
        "mem.usage": { value: 30, available: true },
        "temp.cpu": { value: 42, available: true },
        "fan.cpu": { value: 0, available: false }
      }),
      120
    );
    assert.equal(starLow.canvas.width, 64);
    assert.equal(starLow.canvas.height, 64);
    assert.equal(starLow.isAlert, false);
    const starHigh = starEngine.render(
      starTpl.def,
      starTpl.layerFrames,
      makeSnapshot({
        "cpu.usage": { value: 90, available: true },
        "mem.usage": { value: 92, available: true },
        "temp.cpu": { value: 85, available: true },
        "fan.cpu": { value: 0, available: false }
      }),
      120
    );
    assert.equal(starHigh.isAlert, true);

    const natural = tpls.find((t) => t.id === "natural_expression")!;
    const engine = new ScenePreviewEngine();
    const lowOut = engine.render(
      natural.def,
      natural.layerFrames,
      makeSnapshot({
        "cpu.usage": { value: 10, available: true },
        "gpu.usage": { value: 10, available: true },
        "mem.usage": { value: 35, available: true },
        "temp.cpu": { value: 40, available: true }
      }),
      100
    );
    assert.ok(lowOut.activeComposites.includes("低载打盹"));
    assert.equal(lowOut.isAlert, false);

    const burnOut = engine.render(
      natural.def,
      natural.layerFrames,
      makeSnapshot({
        "cpu.usage": { value: 92, available: true },
        "gpu.usage": { value: 85, available: true },
        "mem.usage": { value: 90, available: true },
        "temp.cpu": { value: 86, available: true }
      }),
      100
    );
    assert.ok(burnOut.activeComposites.includes("满载着火"));
    assert.equal(burnOut.isAlert, true);
    assert.equal(burnOut.isHot, true);

    const outlineTest = createRgba(2, 1);
    setPixel(outlineTest, 0, 0, [16, 20, 32, 255]);
    setPixel(outlineTest, 1, 0, [60, 220, 210, 255]);
    const neon = applyPaletteTintTs(outlineTest, "neon_purple", 1.0);
    assert.deepEqual(getPixel(neon, 0, 0), [16, 20, 32, 255]);
    assert.ok(getPixel(neon, 1, 0)[0] > 80);

    // Export wide 160x64 three-sprites pack with scene assets
    const wide = tpls.find((t) => t.id === "three_sprites")!;
    const built = buildPackV2Zip(
      { id: "three_sprites_e2e", name: "Three Sprites", author: "Tester", macosTemplate: false },
      bakeFallbackTrayFromScene(wide),
      getPresetById("daily_balanced"),
      { def: wide.def, layerFrames: wide.layerFrames }
    );
    assert.ok(built.files.has("three_sprites_e2e/manifest.json"));
    assert.ok(built.files.has("three_sprites_e2e/scene/layers/sprite_cpu/frame_01.png"));
    assert.ok(built.files.has("three_sprites_e2e/scene/layers/sprite_gpu/frame_01.png"));
    const manifest = JSON.parse(built.manifestJson) as { capabilities: { has_pet: boolean }; scene?: { width: number; height: number } };
    assert.equal(manifest.capabilities.has_pet, true);
    assert.equal(manifest.scene?.width, 160);
    assert.equal(manifest.scene?.height, 64);

    // Ensure bakeFallbackTrayFromScene picks hero_star spinning frames instead of waterline's grey tank backdrop
    const starBaked = bakeFallbackTrayFromScene(tpls[0]);
    assert.equal(starBaked.calm.length, 6);
    assert.ok(starBaked.calm[0].img16.data.some((v, i) => v !== starBaked.calm[1].img16.data[i]));
    const calmImg = starBaked.calm[0].img16;
    assert.equal(getPixel(calmImg, 0, 0)[3], 0);
    assert.equal(getPixel(calmImg, 15, 0)[3], 0);
    const centerPx = getPixel(calmImg, 8, 8);
    assert.equal(centerPx[3], 255);
    assert.ok(centerPx[1] > centerPx[0] && centerPx[2] > centerPx[0], "center of baked star should be cyan/blue hero, not grey tank");
  });

  it("creates blank scenes and renders empty canvases or 0-frame layers without throwing", () => {
    const blank = createBlankSceneDef(96, 64);
    assert.equal(blank.width, 96);
    assert.equal(blank.height, 64);
    assert.equal(blank.layers.length, 0);
    assert.equal(blank.composite_rules.length, 0);
    const engine = new ScenePreviewEngine();
    const out = engine.render(blank, new Map(), makeSnapshot({}), 100);
    assert.equal(out.canvas.width, 96);
    assert.equal(out.canvas.height, 64);
    assert.equal(out.activeComposites.length, 0);
    assert.equal(out.isHot, false);
    assert.equal(out.isAlert, false);
    const alphaSum = out.canvas.data.reduce((acc, v, idx) => (idx % 4 === 3 ? acc + v : acc), 0);
    assert.equal(alphaSum, 0);

    // 0-frame blank layer added before attaching images
    blank.layers.push({
      id: "layer_1",
      name: "图层 1",
      enabled: true,
      x: 0,
      y: 0,
      scale: 1,
      z_index: 1,
      opacity: 1,
      frames: [],
      metric: null,
      fallback: null,
      playback: "loop",
      speed_range: [0.6, 3.0],
      level_range: [0, 100],
      visible_gte: null,
      visible_lte: null,
      only_when_composite: false,
      tint_metric: null,
      tint_palette: "none",
      tint_range: [45, 85],
      stages: [],
      opacity_metric: null,
      opacity_metric_range: [0, 100],
      opacity_output_range: [0.2, 1.0]
    });
    const outWithEmptyLayer = engine.render(blank, new Map([["layer_1", []]]), makeSnapshot({}), 100);
    const emptyLayerAlphaSum = outWithEmptyLayer.canvas.data.reduce(
      (acc, v, idx) => (idx % 4 === 3 ? acc + v : acc),
      0
    );
    assert.equal(emptyLayerAlphaSum, 0);
  });

  it("slices selected spritesheet cells, switches animated stages, and fades opacity by metric", () => {
    // 1. Sprite sheet 2x2: row 0 = green/blue centered 2x2 inside 8x8 cells, row 1 = empty + red
    const sheet = createRgba(16, 16);
    setPixel(sheet, 2, 2, [0, 200, 100, 255]);
    setPixel(sheet, 10, 2, [0, 120, 255, 255]);
    // cell 2 (0,1) stays empty
    setPixel(sheet, 10, 10, [255, 40, 20, 255]);

    const info = inspectSpriteSheetCells(sheet, 2, 2);
    assert.equal(info.cellW, 8);
    assert.equal(info.cellH, 8);
    assert.deepEqual(info.nonEmpty, [true, true, false, true]);

    // Extract in custom order: [3, 0, 1] with tight union crop
    const extracted = sliceSpriteSheetCells(sheet, 2, 2, [3, 0, 1], 180, true);
    assert.equal(extracted.length, 3);
    assert.equal(extracted[0].ms, 180);
    assert.equal(extracted[0].image.width, 1);
    assert.equal(extracted[0].image.height, 1);
    assert.deepEqual(getPixel(extracted[0].image, 0, 0), [255, 40, 20, 255]);
    assert.deepEqual(getPixel(extracted[1].image, 0, 0), [0, 200, 100, 255]);
    assert.deepEqual(getPixel(extracted[2].image, 0, 0), [0, 120, 255, 255]);

    // 2. stage_anim + dynamic opacity
    const solid = (r: number, g: number, b: number) => {
      const buf = createRgba(4, 4);
      for (let y = 0; y < 4; y++) {
        for (let x = 0; x < 4; x++) setPixel(buf, x, y, [r, g, b, 255]);
      }
      return buf;
    };

    const scene = createBlankSceneDef(16, 16);
    scene.layers.push(
      {
        id: "stages",
        name: "Stages",
        enabled: true,
        x: 0,
        y: 0,
        scale: 1,
        z_index: 0,
        opacity: 1,
        frames: [
          { file: "s0.png", ms: 200 },
          { file: "s1.png", ms: 200 },
          { file: "h0.png", ms: 200 },
          { file: "h1.png", ms: 200 }
        ],
        metric: "temp.cpu",
        fallback: null,
        playback: "stage_anim",
        speed_range: [1, 1],
        level_range: [0, 100],
        visible_gte: null,
        visible_lte: null,
        only_when_composite: false,
        tint_metric: null,
        tint_palette: "none",
        tint_range: [0, 100],
        stages: [
          { name: "少汗", min_value: 50, frame_start: 0, frame_count: 2, fps: 5 },
          { name: "大汗", min_value: 75, frame_start: 2, frame_count: 2, fps: 10 },
          { name: "待加帧", min_value: 95, frame_start: 4, frame_count: 0, fps: 5 }
        ],
        opacity_metric: null,
        opacity_metric_range: [0, 100],
        opacity_output_range: [0.2, 1.0]
      },
      {
        id: "fader",
        name: "Fader",
        enabled: true,
        x: 8,
        y: 0,
        scale: 1,
        z_index: 1,
        opacity: 1,
        frames: [{ file: "f.png", ms: 200 }],
        metric: null,
        fallback: null,
        playback: "loop",
        speed_range: [1, 1],
        level_range: [0, 100],
        visible_gte: null,
        visible_lte: null,
        only_when_composite: false,
        tint_metric: null,
        tint_palette: "none",
        tint_range: [0, 100],
        stages: [],
        opacity_metric: "battery.level",
        opacity_metric_range: [10, 90],
        opacity_output_range: [0.2, 1.0]
      }
    );

    const frameMap = new Map([
      [
        "stages",
        [
          { rgba: solid(60, 160, 255), ms: 200 },
          { rgba: solid(100, 190, 255), ms: 200 },
          { rgba: solid(255, 70, 20), ms: 200 },
          { rgba: solid(255, 30, 10), ms: 200 }
        ]
      ],
      ["fader", [{ rgba: solid(80, 240, 120), ms: 200 }]]
    ]);

    const engine = new ScenePreviewEngine();
    const out0 = engine.render(
      scene,
      frameMap,
      makeSnapshot({
        "temp.cpu": { value: 40, available: true },
        "battery.level": { value: 10, available: true }
      }),
      50
    );
    assert.deepEqual(getPixel(out0.canvas, 0, 0), [0, 0, 0, 0]);
    assert.ok(Math.abs(getPixel(out0.canvas, 8, 0)[3] - 51) <= 2);

    const out1 = engine.render(
      scene,
      frameMap,
      makeSnapshot({
        "temp.cpu": { value: 60, available: true },
        "battery.level": { value: 90, available: true }
      }),
      50
    );
    assert.deepEqual(getPixel(out1.canvas, 0, 0), [60, 160, 255, 255]);
    assert.equal(getPixel(out1.canvas, 8, 0)[3], 255);

    const out1b = engine.render(
      scene,
      frameMap,
      makeSnapshot({
        "temp.cpu": { value: 60, available: true },
        "battery.level": { value: 90, available: true }
      }),
      210
    );
    assert.deepEqual(getPixel(out1b.canvas, 0, 0), [100, 190, 255, 255]);

    const out2 = engine.render(
      scene,
      frameMap,
      makeSnapshot({
        "temp.cpu": { value: 80, available: true },
        "battery.level": { value: 50, available: true }
      }),
      10
    );
    assert.equal(getPixel(out2.canvas, 0, 0)[0], 255);
    const midA = getPixel(out2.canvas, 8, 0)[3];
    assert.ok(midA >= 145 && midA <= 160, `expected ~153 mid alpha, got ${midA}`);

    const out3 = engine.render(
      scene,
      frameMap,
      makeSnapshot({
        "temp.cpu": { value: 98, available: true },
        "battery.level": { value: 50, available: true }
      }),
      10
    );
    assert.deepEqual(getPixel(out3.canvas, 0, 0), [0, 0, 0, 0]);
  });

  it("supports custom multi-stop tint gradients, inherited tint_range, and full ZIP config round-trip", async () => {
    const img = createRgba(2, 1);
    setPixel(img, 0, 0, [20, 24, 38, 255]); // dark outline preserved
    setPixel(img, 1, 0, [100, 100, 100, 255]);

    const stops = [
      { value: 20, color: "#00ff00", strength: 0 },
      { value: 60, color: "#0000ff", strength: 0.5 },
      { value: 90, color: "#ff0000", strength: 1.0 }
    ];

    const below = applyCustomTintStopsTs(img, stops, 10);
    assert.deepEqual(getPixel(below, 0, 0), [20, 24, 38, 255]);
    assert.deepEqual(getPixel(below, 1, 0), [100, 100, 100, 255]);

    const mid = applyCustomTintStopsTs(img, stops, 75);
    assert.deepEqual(getPixel(mid, 0, 0), [20, 24, 38, 255]);
    const midPx = getPixel(mid, 1, 0);
    assert.ok(midPx[0] > 110 && midPx[2] > 110 && midPx[1] < 35);

    const high = applyCustomTintStopsTs(img, stops, 100);
    const highPx = getPixel(high, 1, 0);
    assert.ok(highPx[0] >= 200 && highPx[1] <= 10 && highPx[2] <= 10 && highPx[3] === 255);

    const cyanImg = createRgba(1, 1);
    setPixel(cyanImg, 0, 0, [52, 224, 214, 255]);
    const cyanToYellow = applyCustomTintStopsTs(
      cyanImg,
      [{ value: 0, color: "#ffbe26", strength: 0.55 }],
      0
    );
    const cyPx = getPixel(cyanToYellow, 0, 0);
    assert.ok(cyPx[0] > cyPx[1] && cyPx[1] > cyPx[2], `expected warm yellow, got ${cyPx.join(",")}`);

    const scene = createBlankSceneDef(16, 16);
    scene.layers.push(
      {
        id: "hero_custom",
        name: "自定义渐变主角",
        enabled: true,
        x: 0,
        y: 0,
        scale: 1,
        z_index: 0,
        opacity: 1,
        frames: [{ file: "frame_01.png", ms: 200 }],
        metric: "cpu.usage",
        fallback: null,
        playback: "loop",
        speed_range: [1, 1],
        level_range: [0, 100],
        visible_gte: null,
        visible_lte: null,
        only_when_composite: false,
        tint_metric: null,
        tint_palette: "custom",
        tint_range: [40, 80],
        tint_stops: stops,
        stages: [],
        opacity_metric: null,
        opacity_metric_range: [0, 100],
        opacity_output_range: [0.2, 1.0]
      },
      {
        id: "wip_empty",
        name: "未加帧空图层",
        enabled: true,
        x: 4,
        y: 4,
        scale: 1,
        z_index: 1,
        opacity: 0.8,
        frames: [],
        metric: "mem.usage",
        fallback: null,
        playback: "stage_anim",
        speed_range: [1, 1],
        level_range: [0, 100],
        visible_gte: null,
        visible_lte: null,
        only_when_composite: false,
        tint_metric: null,
        tint_palette: "none",
        tint_range: [45, 85],
        tint_stops: [],
        stages: [{ name: "低档", min_value: 20, frame_start: 0, frame_count: 0, fps: 4 }],
        opacity_metric: null,
        opacity_metric_range: [0, 100],
        opacity_output_range: [0.2, 1.0]
      }
    );

    const heroPx = createRgba(4, 4);
    for (let y = 0; y < 4; y++) {
      for (let x = 0; x < 4; x++) setPixel(heroPx, x, y, [100, 100, 100, 255]);
    }
    const frameMap = new Map<string, { rgba: RgbaBuffer; ms: number }[]>([
      ["hero_custom", [{ rgba: heroPx, ms: 240 }]],
      ["wip_empty", []]
    ]);

    const engine = new ScenePreviewEngine();
    const out = engine.render(
      scene,
      frameMap,
      makeSnapshot({ "cpu.usage": { value: 60, available: true } }),
      50
    );
    const px = getPixel(out.canvas, 0, 0);
    assert.ok(px[2] > 160 && px[0] < 60, `expected blue tint at cpu=60, got ${px.join(",")}`);

    // Full config ZIP export -> import round-trip (preserving custom tint_stops and 0-frame WIP layer)
    const built = buildPackV2Zip(
      { id: "roundtrip_scene", name: "往返测试场景", author: "Tester", macosTemplate: false },
      bakePixelSafeTrayStates(getLv0StarterTemplates()[0].base16),
      getPresetById("gaming_ai"),
      { def: scene, layerFrames: frameMap }
    );

    const decodeStoredPng = async (bytes: Uint8Array): Promise<RgbaBuffer> => {
      const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
      const w = dv.getUint32(16, false);
      const h = dv.getUint32(20, false);
      // Locate IDAT chunk (starts after 8-byte sig + 25-byte IHDR = 33)
      const idatLen = dv.getUint32(33, false);
      const zlibBytes = bytes.subarray(41, 41 + idatLen);
      const raw = new Uint8Array((w * 4 + 1) * h);
      let zPos = 2; // skip CMF, FLG
      let rPos = 0;
      while (rPos < raw.length && zPos + 5 <= zlibBytes.length) {
        const bFinal = zlibBytes[zPos];
        const bLen = zlibBytes[zPos + 1] | (zlibBytes[zPos + 2] << 8);
        zPos += 5;
        raw.set(zlibBytes.subarray(zPos, zPos + bLen), rPos);
        zPos += bLen;
        rPos += bLen;
        if (bFinal === 1) break;
      }
      const outBuf = createRgba(w, h);
      for (let y = 0; y < h; y++) {
        const rowStart = y * (w * 4 + 1) + 1;
        outBuf.data.set(raw.subarray(rowStart, rowStart + w * 4), y * w * 4);
      }
      return outBuf;
    };

    const imported = await importPackV2Zip(built.zipBytes, decodeStoredPng);
    assert.equal(imported.importedFromClassicTray, false);
    assert.equal(imported.meta.id, "roundtrip_scene");
    assert.equal(imported.meta.name, "往返测试场景");
    assert.equal(imported.bindingProfile?.id, "gaming_ai");
    assert.equal(imported.sceneDef.layers.length, 3);
    assert.equal(imported.sceneDef.layers[0].id, "hero_custom");
    assert.equal(imported.sceneDef.layers[0].tint_palette, "none");
    assert.equal(imported.sceneDef.layers[1].id, "hero_custom_tint");
    assert.equal(imported.sceneDef.layers[1].kind, "tint");
    assert.equal(imported.sceneDef.layers[1].target_layer_id, "hero_custom");
    assert.equal(imported.sceneDef.layers[1].tint_palette, "custom");
    assert.deepEqual(imported.sceneDef.layers[1].tint_stops, stops);
    assert.equal(imported.layerFrames.get("hero_custom")?.length, 1);
    assert.equal(imported.layerFrames.get("hero_custom")?.[0].ms, 240);
    assert.equal(imported.layerFrames.get("wip_empty")?.length, 0);
    assert.equal(imported.sceneDef.layers[2].stages.length, 1);
  });

  it("applies independent targeted & global tint layers cleanly without polluting untargeted sprites", () => {
    const heroImg = createRgba(4, 4);
    const glassImg = createRgba(4, 4);
    for (let y = 0; y < 4; y++) {
      for (let x = 0; x < 4; x++) {
        setPixel(heroImg, x, y, [100, 120, 140, 255]);
        setPixel(glassImg, x, y, [120, 180, 220, 255]);
      }
    }
    const scene = createBlankSceneDef(16, 16);
    scene.layers.push(
      {
        id: "hero",
        name: "Hero",
        kind: "sprite",
        enabled: true,
        x: 0,
        y: 0,
        scale: 1,
        z_index: 0,
        opacity: 1,
        frames: [{ file: "h.png", ms: 200 }],
        metric: "cpu.usage",
        fallback: null,
        playback: "loop",
        speed_range: [1, 1],
        level_range: [0, 100],
        visible_gte: null,
        visible_lte: null,
        only_when_composite: false,
        tint_metric: null,
        tint_palette: "none",
        tint_range: [0, 100],
        stages: [],
        opacity_metric: null,
        opacity_metric_range: [0, 100],
        opacity_output_range: [0.2, 1.0]
      },
      {
        id: "hero_tint",
        name: "Hero Tint",
        kind: "tint",
        target_layer_id: "hero",
        enabled: true,
        x: 0,
        y: 0,
        scale: 1,
        z_index: 0,
        opacity: 1,
        frames: [],
        metric: "temp.cpu",
        fallback: null,
        playback: "loop",
        speed_range: [1, 1],
        level_range: [0, 100],
        visible_gte: null,
        visible_lte: null,
        only_when_composite: false,
        tint_metric: null,
        tint_palette: "custom",
        tint_range: [40, 90],
        tint_stops: [
          { value: 40, color: "#00ff00", strength: 0 },
          { value: 90, color: "#ff0000", strength: 1 }
        ],
        stages: [],
        opacity_metric: null,
        opacity_metric_range: [0, 100],
        opacity_output_range: [0.2, 1.0]
      },
      {
        id: "glass",
        name: "Glass",
        kind: "sprite",
        enabled: true,
        x: 8,
        y: 0,
        scale: 1,
        z_index: 2,
        opacity: 1,
        frames: [{ file: "g.png", ms: 200 }],
        metric: null,
        fallback: null,
        playback: "loop",
        speed_range: [1, 1],
        level_range: [0, 100],
        visible_gte: null,
        visible_lte: null,
        only_when_composite: false,
        tint_metric: null,
        tint_palette: "none",
        tint_range: [0, 100],
        stages: [],
        opacity_metric: null,
        opacity_metric_range: [0, 100],
        opacity_output_range: [0.2, 1.0]
      }
    );

    const engine = new ScenePreviewEngine();
    const out = engine.render(
      scene,
      new Map([
        ["hero", [{ rgba: heroImg, ms: 200 }]],
        ["hero_tint", []],
        ["glass", [{ rgba: glassImg, ms: 200 }]]
      ]),
      makeSnapshot({ "temp.cpu": { value: 90, available: true } }),
      50
    );
    const outPx = getPixel(out.canvas, 0, 0);
    assert.ok(outPx[0] >= 200 && outPx[1] <= 10 && outPx[2] <= 10 && outPx[3] === 255);
    assert.deepEqual(getPixel(out.canvas, 8, 0), [120, 180, 220, 255]);
  });

  it("provides complete zh-CN/en-US i18n parity and domain translation helpers", () => {
    const zhKeys = Object.keys(MESSAGES["zh-CN"]).sort();
    const enKeys = Object.keys(MESSAGES["en-US"]).sort();
    assert.deepEqual(enKeys, zhKeys, "zh-CN and en-US message dictionaries must have identical keys");

    for (const k of zhKeys) {
      assert.ok(MESSAGES["zh-CN"][k].length > 0, `zh-CN key ${k} must be non-empty`);
      assert.ok(MESSAGES["en-US"][k].length > 0, `en-US key ${k} must be non-empty`);
    }

    const prevLang = getLang();
    try {
      setLang("en-US");
      assert.equal(getLang(), "en-US");
      assert.equal(t("hdr.wsScene"), "Scene Editor");
      assert.equal(t("hdr.sceneLayersBadge", { w: 64, h: 64, count: 3 }), "64×64 · 3 Layers");
      assert.equal(metricLabel("cpu.usage"), "CPU Usage");
      assert.equal(propLabel("builtin:mem_bar"), "RAM Stick");
      assert.equal(presetName("daily_balanced"), "Daily Balanced");
      assert.equal(tintPaletteLabel("thermal"), "Thermal Red (Normal → Orange → Red)");
      assert.ok(sceneTemplateName("star_aqua_tank").includes("Star Aqua Tank"));
      assert.ok(builtinAssetName("hero_star_spin").includes("Spinning Star Sprite"));
      assert.equal(
        localizeResolverDesc("gpu.usage(降级->cpu.usage) 75% | 水位 fan.cpu 2150rpm"),
        "gpu.usage(fallback->cpu.usage) 75% | Fill fan.cpu 2150rpm"
      );
      assert.ok(localizeRevivalWarning("有效轮廓占比偏低（<22%）")?.includes("<22%"));

      setLang("zh-CN");
      assert.equal(getLang(), "zh-CN");
      assert.equal(t("hdr.wsScene"), "场景创作");
      assert.equal(metricLabel("cpu.usage"), "CPU 占用");
      assert.equal(propLabel("builtin:mem_bar"), "内存条 (RAM)");
      assert.equal(presetName("daily_balanced"), "日常综合");
    } finally {
      setLang(prevLang);
    }
  });
});
