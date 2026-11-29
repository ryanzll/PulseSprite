import {
  decimateFrames,
  decodeGif,
  extractApngFrames,
  sliceSpriteSheet,
  type DecodedFrame
} from "./core/animDecoder.ts";
import {
  cloneRgba,
  createRgba,
  getLv0StarterTemplates,
  scaleNearest,
  setPixel
} from "./core/builtinProps.ts";
import {
  compositeTrayCombo,
  normalizeHexColor,
  type CompositedPreviewFrame,
  type PreviewDisplaySize
} from "./core/previewCompositor.ts";
import {
  PreviewResolver,
  computeRatio,
  effectiveFrameDelayMs,
  type PreviewResolved,
  type SimSnapshotMap
} from "./core/resolverPreview.ts";
import {
  DEFAULT_REVIVAL_OPTIONS,
  bakePixelSafeTrayStates,
  makeMultiSizeFrame,
  preprocessSingleImage,
  type RevivalOptions
} from "./core/singleImageRevival.ts";
import {
  STANDARD_METRICS,
  TRAY_STATES,
  defaultFillRangeForMetric,
  getPresetById,
  getPresetProfiles,
  type BakedTrayStates,
  type BindingProfile,
  type FillStyle,
  type MoodTintLevel,
  type RgbaBuffer,
  type TrayMode,
  type TrayStateName
} from "./core/types.ts";
import {
  buildPackV2Zip,
  exportPackToDirectory,
  triggerZipDownload,
  type BuiltPackV2Result,
  type PackMeta
} from "./core/zipExporter.ts";
import {
  applyDomTranslations,
  getLang,
  localizeErrorMessage,
  localizeResolverDesc,
  localizeRevivalWarning,
  lv0TemplateName,
  metricLabel,
  presetName,
  setLang,
  t,
  type StudioLang
} from "./i18n.ts";
import { SceneEditorController } from "./sceneEditor.ts";

interface SimMetricEntry {
  value: number;
  available: boolean;
}

const templates = getLv0StarterTemplates();

let workspaceMode: "scene" | "tray" = "scene";
let sceneEditor: SceneEditorController | null = null;

let activeLevel: "lv0" | "lv1" | "lv2" | "lv3" = "lv0";
let selectedTemplateId = templates[0].id;
let bakedStates: BakedTrayStates = bakePixelSafeTrayStates(templates[0].base16);
let packRevision = 1;

// Lv 1 state
let lv1SourceImage: RgbaBuffer | null = null;
let lv1Options: RevivalOptions = { ...DEFAULT_REVIVAL_OPTIONS };

// Lv 2 state
let lv2DecodedFrames: DecodedFrame[] = [];
let lv2SourceFile: File | null = null;

// Lv 3 state
let lv3ActiveState: TrayStateName = "calm";
let lv3ReplaceIdx: number | null = null;

// Preview & simulation state
let displaySize: PreviewDisplaySize = 16;
let showZoomGrid = true;
let zoomBgTheme: "dark" | "light" = "dark";
let isPlaying = true;
let previewLockMode: "auto" | "manual" = "auto";
let manualState: TrayStateName = "calm";
let manualMood: MoodTintLevel = "normal";
let manualFillStyle: FillStyle = "backdrop";
let manualFillLevel = 4;
let manualFillColor = "#36d7cf";

let packMeta: PackMeta = {
  id: "custom_sprite_v2",
  name: t("tray.metaDefaultName"),
  author: "PulseSprite Studio User",
  macosTemplate: false
};

let bindingProfile: BindingProfile = getPresetById("daily_balanced");
const resolver = new PreviewResolver(bindingProfile);

const simMetrics: Record<string, SimMetricEntry> = {};
for (const m of STANDARD_METRICS) {
  simMetrics[m.key] = { value: m.defaultVal, available: m.defaultAvailable };
}

let simClockMs = 0;
let lastResolved: PreviewResolved = resolver.process(buildSimSnapshot(), 0);
let currentComboKey = "";
let currentCompositedFrames: CompositedPreviewFrame[] = [];
let previewFrameIdx = 0;
let animTimerId: number | null = null;
let cachedBuildResult: BuiltPackV2Result | null = null;

function el<T extends HTMLElement>(id: string): T {
  const node = document.getElementById(id);
  if (!node) throw new Error(`Missing DOM element #${id}`);
  return node as T;
}

function showToast(msg: string): void {
  el("top-toast").textContent = msg;
}

function drawRgbaToCanvas(canvas: HTMLCanvasElement, img: RgbaBuffer, scale = 1): void {
  const targetW = img.width * scale;
  const targetH = img.height * scale;
  if (canvas.width !== targetW || canvas.height !== targetH) {
    canvas.width = targetW;
    canvas.height = targetH;
  }
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const off = document.createElement("canvas");
  off.width = img.width;
  off.height = img.height;
  const offCtx = off.getContext("2d");
  if (!offCtx) return;

  const imgData = new ImageData(new Uint8ClampedArray(img.data), img.width, img.height);
  offCtx.putImageData(imgData, 0, 0);

  ctx.imageSmoothingEnabled = false;
  ctx.clearRect(0, 0, targetW, targetH);
  ctx.drawImage(off, 0, 0, targetW, targetH);
}

function drawZoomCanvas(canvas: HTMLCanvasElement, img: RgbaBuffer, scale: number, withGrid: boolean): void {
  drawRgbaToCanvas(canvas, img, scale);
  if (!withGrid) return;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  ctx.strokeStyle = "rgba(255, 255, 255, 0.14)";
  ctx.lineWidth = 1;
  ctx.beginPath();
  for (let x = 1; x < img.width; x++) {
    const px = x * scale + 0.5;
    ctx.moveTo(px, 0);
    ctx.lineTo(px, canvas.height);
  }
  for (let y = 1; y < img.height; y++) {
    const py = y * scale + 0.5;
    ctx.moveTo(0, py);
    ctx.lineTo(canvas.width, py);
  }
  ctx.stroke();
}

function buildSimSnapshot(): SimSnapshotMap {
  const snap: SimSnapshotMap = {};
  for (const meta of STANDARD_METRICS) {
    const cur = simMetrics[meta.key] ?? { value: 0, available: false };
    snap[meta.key] = {
      value: cur.value,
      ratio: computeRatio(meta.key, cur.value),
      unit: meta.unit,
      available: cur.available
    };
  }
  return snap;
}

function fillMetricSelect(selectEl: HTMLSelectElement, allowNone: boolean, selectedVal: string): void {
  selectEl.innerHTML = "";
  if (allowNone) {
    const noneOpt = document.createElement("option");
    noneOpt.value = "";
    noneOpt.textContent = t("tray.noFallback");
    selectEl.appendChild(noneOpt);
  }
  for (const m of STANDARD_METRICS) {
    const opt = document.createElement("option");
    opt.value = m.key;
    opt.textContent = `${m.key} (${metricLabel(m.key)})`;
    selectEl.appendChild(opt);
  }
  selectEl.value = selectedVal;
}

function buildDemoMascotImage(): RgbaBuffer {
  const size = 128;
  const off = document.createElement("canvas");
  off.width = size;
  off.height = size;
  const ctx = off.getContext("2d");
  if (!ctx) return createRgba(size, size);

  // Soft solid studio background so floodfill can demonstrate removal cleanly
  ctx.fillStyle = "#f2f6fc";
  ctx.fillRect(0, 0, size, size);

  // Cute droplet character silhouette with dark outline
  ctx.lineWidth = 7;
  ctx.strokeStyle = "#141828";
  ctx.fillStyle = "#2cd8d0";
  ctx.beginPath();
  ctx.moveTo(64, 14);
  ctx.bezierCurveTo(96, 48, 108, 72, 104, 94);
  ctx.bezierCurveTo(100, 112, 84, 118, 64, 118);
  ctx.bezierCurveTo(44, 118, 28, 112, 24, 94);
  ctx.bezierCurveTo(20, 72, 32, 48, 64, 14);
  ctx.closePath();
  ctx.fill();
  ctx.stroke();

  // Inner highlight
  ctx.fillStyle = "#a9fff9";
  ctx.beginPath();
  ctx.ellipse(50, 48, 8, 14, -0.35, 0, Math.PI * 2);
  ctx.fill();

  // Eyes
  ctx.fillStyle = "#121828";
  ctx.beginPath();
  ctx.arc(47, 74, 6.5, 0, Math.PI * 2);
  ctx.arc(81, 74, 6.5, 0, Math.PI * 2);
  ctx.fill();

  ctx.fillStyle = "#ffffff";
  ctx.beginPath();
  ctx.arc(49, 72, 2.2, 0, Math.PI * 2);
  ctx.arc(83, 72, 2.2, 0, Math.PI * 2);
  ctx.fill();

  // Cheeks & smile
  ctx.fillStyle = "#ff789c";
  ctx.beginPath();
  ctx.ellipse(36, 85, 6, 3.5, 0, 0, Math.PI * 2);
  ctx.ellipse(92, 85, 6, 3.5, 0, 0, Math.PI * 2);
  ctx.fill();

  ctx.strokeStyle = "#141828";
  ctx.lineWidth = 4;
  ctx.lineCap = "round";
  ctx.beginPath();
  ctx.arc(64, 84, 7, 0.15 * Math.PI, 0.85 * Math.PI);
  ctx.stroke();

  const imgData = ctx.getImageData(0, 0, size, size);
  return { width: size, height: size, data: new Uint8ClampedArray(imgData.data) };
}

async function decodeFileToRgba(file: File): Promise<RgbaBuffer> {
  const bitmap = await createImageBitmap(file);
  try {
    const off = document.createElement("canvas");
    off.width = bitmap.width;
    off.height = bitmap.height;
    const ctx = off.getContext("2d");
    if (!ctx) throw new Error("无法创建离屏 Canvas 上下文");
    ctx.drawImage(bitmap, 0, 0);
    const data = ctx.getImageData(0, 0, bitmap.width, bitmap.height);
    return {
      width: bitmap.width,
      height: bitmap.height,
      data: new Uint8ClampedArray(data.data)
    };
  } finally {
    bitmap.close();
  }
}

async function decodePngBytesInBrowser(bytes: Uint8Array): Promise<RgbaBuffer> {
  const copy = new Uint8Array(bytes);
  const blob = new Blob([copy], { type: "image/png" });
  const bitmap = await createImageBitmap(blob);
  try {
    const off = document.createElement("canvas");
    off.width = bitmap.width;
    off.height = bitmap.height;
    const ctx = off.getContext("2d");
    if (!ctx) throw new Error("无法创建离屏 PNG 解码上下文");
    ctx.drawImage(bitmap, 0, 0);
    const data = ctx.getImageData(0, 0, bitmap.width, bitmap.height);
    return {
      width: bitmap.width,
      height: bitmap.height,
      data: new Uint8ClampedArray(data.data)
    };
  } finally {
    bitmap.close();
  }
}

async function decodeApngFramesInBrowser(bytes: Uint8Array): Promise<DecodedFrame[]> {
  const { canvasWidth, canvasHeight, frames } = extractApngFrames(bytes);
  const off = document.createElement("canvas");
  off.width = canvasWidth;
  off.height = canvasHeight;
  const ctx = off.getContext("2d");
  if (!ctx) throw new Error("无法创建 APNG 合成上下文");

  const out: DecodedFrame[] = [];
  for (const f of frames) {
    const prevSnapshot =
      f.disposeOp === 2 ? ctx.getImageData(0, 0, canvasWidth, canvasHeight) : null;
    if (f.blendOp === 0) {
      ctx.clearRect(f.xOffset, f.yOffset, f.width, f.height);
    }

    const blob = new Blob([new Uint8Array(f.pngBytes)], { type: "image/png" });
    const bitmap = await createImageBitmap(blob);
    try {
      ctx.drawImage(bitmap, f.xOffset, f.yOffset);
    } finally {
      bitmap.close();
    }

    const full = ctx.getImageData(0, 0, canvasWidth, canvasHeight);
    out.push({
      image: {
        width: canvasWidth,
        height: canvasHeight,
        data: new Uint8ClampedArray(full.data)
      },
      ms: f.ms
    });

    if (f.disposeOp === 1) {
      ctx.clearRect(f.xOffset, f.yOffset, f.width, f.height);
    } else if (f.disposeOp === 2 && prevSnapshot) {
      ctx.putImageData(prevSnapshot, 0, 0);
    }
  }
  return out;
}

function getTotalFrameCount(): number {
  return TRAY_STATES.reduce((acc, st) => acc + bakedStates[st].length, 0);
}

function markPackDirty(): void {
  packRevision++;
  cachedBuildResult = null;
  updateHeaderBadges();
  renderAllStatesStrips();
  renderLv3Frames();
  refreshExportSummary();
  syncPreviewCombo(false);
}

function updateHeaderBadges(): void {
  el("hdr-pack-id").textContent = packMeta.id.trim() || "custom_sprite_v2";
  if (workspaceMode === "scene" && sceneEditor) {
    const dims = sceneEditor.getSceneDims();
    const count = sceneEditor.getSceneLayerCount();
    el("hdr-frame-count").textContent =
      count === 0
        ? t("hdr.blankCanvasBadge", { w: dims.w, h: dims.h })
        : t("hdr.sceneLayersBadge", { w: dims.w, h: dims.h, count });
    el("hdr-level-badge").textContent = t("hdr.wsScene");
    return;
  }
  el("hdr-frame-count").textContent = t("hdr.trayFramesBadge", { count: getTotalFrameCount() });
  const labels: Record<typeof activeLevel, string> = {
    lv0: t("tray.lv0Tab"),
    lv1: t("tray.lv1Tab"),
    lv2: t("tray.lv2Tab"),
    lv3: t("tray.lv3Tab")
  };
  el("hdr-level-badge").textContent = labels[activeLevel];
}

function setWorkspaceMode(mode: "scene" | "tray"): void {
  workspaceMode = mode;
  el("btn-ws-scene").classList.toggle("active", mode === "scene");
  el("btn-ws-tray").classList.toggle("active", mode === "tray");
  el("workspace-scene").classList.toggle("hidden", mode !== "scene");
  el("workspace-tray").classList.toggle("hidden", mode !== "tray");
  document.querySelectorAll<HTMLElement>(".scene-only").forEach((n) => n.classList.toggle("hidden", mode !== "scene"));
  document.querySelectorAll<HTMLElement>(".tray-only").forEach((n) => n.classList.toggle("hidden", mode !== "tray"));
  if (mode === "scene" && sceneEditor) {
    sceneEditor.renderAll();
  }
  updateHeaderBadges();
}

function switchLevel(level: "lv0" | "lv1" | "lv2" | "lv3"): void {
  activeLevel = level;
  document.querySelectorAll<HTMLButtonElement>(".level-tab").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.level === level);
  });
  document.querySelectorAll<HTMLElement>(".level-panel").forEach((p) => {
    p.classList.toggle("active", p.id === `panel-${level}`);
  });
  updateHeaderBadges();
}

function renderLv0Templates(): void {
  const container = el("lv0-templates");
  container.innerHTML = "";
  for (const tpl of templates) {
    const card = document.createElement("div");
    card.className = "template-card" + (selectedTemplateId === tpl.id ? " active" : "");

    const tplTitle = lv0TemplateName(tpl.id, tpl.name);
    const left = document.createElement("div");
    left.className = "template-left";
    const cvs = document.createElement("canvas");
    drawRgbaToCanvas(cvs, tpl.base16, 3);
    const info = document.createElement("div");
    const title = document.createElement("div");
    title.className = "subcard-title";
    title.textContent = tplTitle;
    const sub = document.createElement("div");
    sub.className = "muted-tag";
    sub.textContent = t("tray.tplSub", { id: tpl.id });
    info.append(title, sub);
    left.append(cvs, info);

    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "btn btn-xs" + (selectedTemplateId === tpl.id ? " btn-primary" : "");
    btn.textContent = selectedTemplateId === tpl.id ? t("tray.tplUsing") : t("tray.tplUse");
    btn.onclick = () => {
      selectedTemplateId = tpl.id;
      bakedStates = bakePixelSafeTrayStates(tpl.base16);
      renderLv0Templates();
      markPackDirty();
      showToast(t("toast.tplBaked", { name: tplTitle }));
    };

    card.append(left, btn);
    container.appendChild(card);
  }
}

function renderStateStripInto(container: HTMLElement): void {
  container.innerHTML = "";
  for (const stateName of TRAY_STATES) {
    const chip = document.createElement("button");
    chip.type = "button";
    chip.className = "baked-state-chip" + (lv3ActiveState === stateName ? " active" : "");
    chip.title = t("tray.chipTitle", { state: stateName });

    const thumbs = document.createElement("div");
    thumbs.className = "baked-state-thumbs";
    for (const f of bakedStates[stateName]) {
      const cvs = document.createElement("canvas");
      drawRgbaToCanvas(cvs, f.img16, 2);
      thumbs.appendChild(cvs);
    }

    const label = document.createElement("span");
    label.className = "baked-state-label";
    label.textContent = `${stateName} (${bakedStates[stateName].length})`;

    chip.append(thumbs, label);
    chip.onclick = () => {
      lv3ActiveState = stateName;
      renderAllStatesStrips();
      renderLv3Pills();
      renderLv3Frames();
      switchLevel("lv3");
    };
    container.appendChild(chip);
  }
}

function renderAllStatesStrips(): void {
  renderStateStripInto(el("lv1-baked-strip"));
  renderStateStripInto(el("all-states-strip"));
}

function runLv1Revival(bakeToPack: boolean): void {
  if (!lv1SourceImage) return;
  const res = preprocessSingleImage(lv1SourceImage, lv1Options);

  const trimCvs = el<HTMLCanvasElement>("lv1-preview-trimmed");
  const fitSize = Math.max(res.trimmedPreview.width, res.trimmedPreview.height);
  const trimScaled = fitSize > 64 ? scaleNearest(res.trimmedPreview, 64) : res.trimmedPreview;
  drawRgbaToCanvas(trimCvs, trimScaled, fitSize <= 32 ? 2 : 1);

  const b16Cvs = el<HTMLCanvasElement>("lv1-preview-base16");
  drawRgbaToCanvas(b16Cvs, res.base16, 4);

  const statsEl = el("lv1-metrics");
  statsEl.innerHTML = "";
  const line1 = document.createElement("div");
  line1.textContent = t("tray.lv1Stats1", {
    w: lv1SourceImage.width,
    h: lv1SourceImage.height,
    cw: res.trimmedPreview.width,
    ch: res.trimmedPreview.height
  });
  const line2 = document.createElement("div");
  line2.textContent = t("tray.lv1Stats2", {
    ratio: (res.opaqueRatio * 100).toFixed(1),
    contrast: res.edgeContrast.toFixed(1)
  });
  statsEl.append(line1, line2);

  const warnEl = el("lv1-warning");
  const localizedWarn = localizeRevivalWarning(res.warning);
  if (localizedWarn) {
    warnEl.textContent = t("tray.lv1WarnPrefix", { msg: localizedWarn });
    warnEl.classList.remove("hidden");
  } else {
    warnEl.textContent = "";
    warnEl.classList.add("hidden");
  }

  if (bakeToPack) {
    bakedStates = bakePixelSafeTrayStates(res.base16);
    markPackDirty();
    showToast(t("toast.lv1Done"));
  }
}

async function handleLv1File(file: File): Promise<void> {
  try {
    lv1SourceImage = await decodeFileToRgba(file);
    runLv1Revival(true);
  } catch (err) {
    showToast(t("toast.imgLoadFailed", { err: String(err) }));
  }
}

async function processLv2Source(): Promise<void> {
  if (!lv2SourceFile) return;
  const statusEl = el("lv2-status");
  const applyBtn = el<HTMLButtonElement>("btn-lv2-apply");
  const mode = el<HTMLSelectElement>("lv2-import-mode").value;
  const maxFrames = parseInt(el<HTMLSelectElement>("lv2-max-frames").value, 10) || 4;
  const addOutline = el<HTMLInputElement>("lv2-add-outline").checked;

  try {
    const bytes = new Uint8Array(await lv2SourceFile.arrayBuffer());
    const lowerName = lv2SourceFile.name.toLowerCase();
    let rawFrames: DecodedFrame[] = [];
    let sourceDesc = "";

    if (mode === "spritesheet") {
      const rgba = await decodeFileToRgba(lv2SourceFile);
      const cols = parseInt(el<HTMLInputElement>("lv2-cols").value, 10) || 4;
      const rows = parseInt(el<HTMLInputElement>("lv2-rows").value, 10) || 1;
      const defaultMs = parseInt(el<HTMLInputElement>("lv2-default-ms").value, 10) || 300;
      rawFrames = sliceSpriteSheet(rgba, cols, rows, defaultMs);
      sourceDesc = t("tray.lv2SrcSheet", { cols, rows });
    } else if (lowerName.endsWith(".gif") || (bytes[0] === 0x47 && bytes[1] === 0x49 && bytes[2] === 0x46)) {
      rawFrames = decodeGif(bytes);
      sourceDesc = "GIF";
    } else if (
      lowerName.endsWith(".png") ||
      (bytes[0] === 137 && bytes[1] === 80 && bytes[2] === 78 && bytes[3] === 71)
    ) {
      rawFrames = await decodeApngFramesInBrowser(bytes);
      sourceDesc = rawFrames.length > 1 ? "APNG" : t("tray.lv2SrcStaticPng");
    } else {
      const rgba = await decodeFileToRgba(lv2SourceFile);
      rawFrames = [{ image: rgba, ms: 500 }];
      sourceDesc = t("tray.lv2SrcStaticBmp");
    }

    if (rawFrames.length === 0) {
      throw new Error(t("tray.lv2ErrNoFrames"));
    }

    lv2DecodedFrames = decimateFrames(rawFrames, maxFrames, addOutline);
    statusEl.textContent = t("tray.lv2DecodedSummary", {
      src: sourceDesc,
      raw: rawFrames.length,
      out: lv2DecodedFrames.length
    });
    applyBtn.disabled = lv2DecodedFrames.length === 0;

    const strip = el("lv2-decoded-strip");
    strip.innerHTML = "";
    lv2DecodedFrames.forEach((f, idx) => {
      const box = document.createElement("div");
      box.className = "decoded-item";
      const cvs = document.createElement("canvas");
      drawRgbaToCanvas(cvs, f.image, 3);
      const lbl = document.createElement("span");
      lbl.textContent = `#${idx + 1} ${f.ms}ms`;
      box.append(cvs, lbl);
      strip.appendChild(box);
    });
  } catch (err) {
    lv2DecodedFrames = [];
    applyBtn.disabled = true;
    statusEl.textContent = t("tray.lv2DecodeErr", { err: String(err) });
  }
}

function renderLv3Pills(): void {
  const pills = el("lv3-state-pills");
  pills.innerHTML = "";
  for (const st of TRAY_STATES) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "btn btn-xs" + (lv3ActiveState === st ? " active" : "");
    btn.textContent = `${st} (${bakedStates[st].length})`;
    btn.onclick = () => {
      lv3ActiveState = st;
      renderAllStatesStrips();
      renderLv3Pills();
      renderLv3Frames();
    };
    pills.appendChild(btn);
  }
}

function renderLv3Frames(): void {
  renderLv3Pills();
  const frames = bakedStates[lv3ActiveState];
  const totalMs = frames.reduce((a, b) => a + b.ms, 0);
  const avgMs = frames.length > 0 ? totalMs / frames.length : 500;
  const avgFps = 1000 / Math.max(1, avgMs);
  el("lv3-state-stats").textContent = t("tray.lv3StateStats", {
    count: frames.length,
    total: totalMs,
    fps: avgFps.toFixed(2)
  });

  const list = el("lv3-frames-list");
  list.innerHTML = "";

  frames.forEach((frame, idx) => {
    const row = document.createElement("div");
    row.className = "frame-row";

    const cvs = document.createElement("canvas");
    drawRgbaToCanvas(cvs, frame.img16, 3);

    const body = document.createElement("div");
    body.className = "frame-row-body";

    const top = document.createElement("div");
    top.className = "frame-row-top";
    const fname = document.createElement("code");
    fname.textContent = `${lv3ActiveState}_${String(idx + 1).padStart(2, "0")}.png`;

    const msWrap = document.createElement("div");
    msWrap.className = "frame-ms-wrap";
    const msInp = document.createElement("input");
    msInp.type = "number";
    msInp.min = "80";
    msInp.max = "10000";
    msInp.step = "10";
    msInp.value = String(frame.ms);
    msInp.onchange = () => {
      const clamped = Math.min(10000, Math.max(80, Math.round(Number(msInp.value) || 500)));
      frame.ms = clamped;
      msInp.value = String(clamped);
      markPackDirty();
    };
    const msUnit = document.createElement("span");
    msUnit.className = "muted-tag";
    msUnit.textContent = "ms";
    msWrap.append(msInp, msUnit);
    top.append(fname, msWrap);

    const btns = document.createElement("div");
    btns.className = "frame-row-btns";

    for (const presetMs of [200, 350, 450, 1600]) {
      const qBtn = document.createElement("button");
      qBtn.type = "button";
      qBtn.className = "btn btn-xs";
      qBtn.textContent = `${presetMs}`;
      qBtn.title = t("tray.lv3PresetMsTitle", { ms: presetMs });
      qBtn.onclick = () => {
        frame.ms = presetMs;
        markPackDirty();
      };
      btns.appendChild(qBtn);
    }

    const upBtn = document.createElement("button");
    upBtn.type = "button";
    upBtn.className = "btn btn-xs";
    upBtn.textContent = "↑";
    upBtn.disabled = idx === 0;
    upBtn.onclick = () => {
      [frames[idx - 1], frames[idx]] = [frames[idx], frames[idx - 1]];
      markPackDirty();
    };

    const downBtn = document.createElement("button");
    downBtn.type = "button";
    downBtn.className = "btn btn-xs";
    downBtn.textContent = "↓";
    downBtn.disabled = idx === frames.length - 1;
    downBtn.onclick = () => {
      [frames[idx + 1], frames[idx]] = [frames[idx], frames[idx + 1]];
      markPackDirty();
    };

    const dupBtn = document.createElement("button");
    dupBtn.type = "button";
    dupBtn.className = "btn btn-xs";
    dupBtn.textContent = t("tray.lv3Dup");
    dupBtn.onclick = () => {
      frames.splice(idx + 1, 0, makeMultiSizeFrame(cloneRgba(frame.img16), frame.ms));
      markPackDirty();
    };

    const repBtn = document.createElement("button");
    repBtn.type = "button";
    repBtn.className = "btn btn-xs";
    repBtn.textContent = t("tray.lv3Replace");
    repBtn.onclick = () => {
      lv3ReplaceIdx = idx;
      el<HTMLInputElement>("lv3-replace-input").click();
    };

    const delBtn = document.createElement("button");
    delBtn.type = "button";
    delBtn.className = "btn btn-xs btn-danger";
    delBtn.textContent = t("sc.delShort");
    delBtn.disabled = frames.length <= 1;
    delBtn.onclick = () => {
      if (frames.length <= 1) return;
      frames.splice(idx, 1);
      markPackDirty();
    };

    btns.append(upBtn, downBtn, dupBtn, repBtn, delBtn);
    body.append(top, btns);
    row.append(cvs, body);
    list.appendChild(row);
  });
}

// ==================== CENTER COLUMN: PREVIEW & SIMULATOR ====================

function getActiveVisualTuple(): {
  state: TrayStateName;
  mood: MoodTintLevel;
  fillStyle: FillStyle;
  fillLevel: number;
  fillColor: string;
  speedMultiplier: number;
  desc: string;
  targetFps: number;
} {
  if (previewLockMode === "manual") {
    return {
      state: manualState,
      mood: manualMood,
      fillStyle: manualFillStyle,
      fillLevel: manualFillLevel,
      fillColor: manualFillColor,
      speedMultiplier: 1.0,
      desc: t("tray.manualDesc", {
        state: manualState,
        fillStyle: manualFillStyle,
        fillLevel: manualFillLevel
      }),
      targetFps: 2.0
    };
  }
  return {
    state: lastResolved.state,
    mood: lastResolved.moodTint,
    fillStyle: lastResolved.fillStyle,
    fillLevel: lastResolved.fillLevel,
    fillColor: lastResolved.fillColor,
    speedMultiplier: lastResolved.speedMultiplier,
    desc: localizeResolverDesc(lastResolved.statusDesc),
    targetFps: lastResolved.targetFps
  };
}

function drawCurrentPreviewFrame(): void {
  if (currentCompositedFrames.length === 0) return;
  const idx = previewFrameIdx % currentCompositedFrames.length;
  const frame = currentCompositedFrames[idx];
  const vis = getActiveVisualTuple();

  drawRgbaToCanvas(el<HTMLCanvasElement>("canvas-tb-dark"), frame.image, 1);
  drawRgbaToCanvas(el<HTMLCanvasElement>("canvas-tb-light"), frame.image, 1);

  const zoomScale = displaySize <= 20 ? 6 : 4;
  drawZoomCanvas(el<HTMLCanvasElement>("canvas-zoom-6x"), frame.image, zoomScale, showZoomGrid);

  const delayMs = effectiveFrameDelayMs(
    currentCompositedFrames.map((f) => f.ms),
    idx,
    vis.speedMultiplier
  );
  el("zoom-px-label").textContent = String(displaySize);
  const fillInfo =
    vis.fillStyle === "none"
      ? "none"
      : `${vis.fillStyle} ${vis.fillLevel}/8 ${vis.fillColor}`;
  el("out-combo").textContent = `${vis.state} / ${vis.mood} / ${fillInfo}`;
  el("out-timing").textContent = t("tray.timingLine", {
    fps: vis.targetFps.toFixed(1),
    speed: vis.speedMultiplier.toFixed(2),
    delay: delayMs,
    idx: idx + 1,
    total: currentCompositedFrames.length
  });
  el("out-desc").textContent = vis.desc;
}

function scheduleNextAnimTick(): void {
  if (animTimerId !== null) {
    window.clearTimeout(animTimerId);
    animTimerId = null;
  }
  if (!isPlaying || currentCompositedFrames.length === 0) return;
  const vis = getActiveVisualTuple();
  const delayMs = effectiveFrameDelayMs(
    currentCompositedFrames.map((f) => f.ms),
    previewFrameIdx,
    vis.speedMultiplier
  );
  animTimerId = window.setTimeout(() => {
    previewFrameIdx = (previewFrameIdx + 1) % Math.max(1, currentCompositedFrames.length);
    drawCurrentPreviewFrame();
    scheduleNextAnimTick();
  }, delayMs);
}

function syncPreviewCombo(preserveIndexOnSameCombo: boolean): void {
  const vis = getActiveVisualTuple();
  const nextKey = `${packRevision}|${vis.state}|${vis.mood}|${vis.fillStyle}|${vis.fillLevel}|${vis.fillColor}|${displaySize}`;
  if (nextKey !== currentComboKey || !preserveIndexOnSameCombo) {
    currentComboKey = nextKey;
    const baseFrames = bakedStates[vis.state] ?? bakedStates.calm;
    currentCompositedFrames = compositeTrayCombo(
      vis.state,
      baseFrames,
      vis.mood,
      vis.fillStyle,
      vis.fillLevel,
      vis.fillColor,
      displaySize
    );
    previewFrameIdx = 0;
    drawCurrentPreviewFrame();
    scheduleNextAnimTick();
  } else {
    // Pure speed change: do not reset frame index
    drawCurrentPreviewFrame();
  }
}

function stepSimulationTick(advanceMs = 1000): void {
  simClockMs += advanceMs;
  lastResolved = resolver.process(buildSimSnapshot(), simClockMs);
  syncPreviewCombo(true);
}

function renderSimMetricsGrid(): void {
  const grid = el("sim-metrics-grid");
  grid.innerHTML = "";
  for (const meta of STANDARD_METRICS) {
    const entry = simMetrics[meta.key];
    const card = document.createElement("div");
    card.className = "sim-card" + (entry.available ? "" : " na");

    const top = document.createElement("div");
    top.className = "sim-card-top";
    const nameEl = document.createElement("strong");
    nameEl.textContent = metricLabel(meta.key);
    const valEl = document.createElement("span");
    valEl.textContent = entry.available ? `${entry.value} ${meta.unit}` : "N/A";
    top.append(nameEl, valEl);

    const keyEl = document.createElement("div");
    keyEl.className = "sim-card-key";
    keyEl.textContent = meta.key;

    const slider = document.createElement("input");
    slider.type = "range";
    slider.min = "0";
    slider.max = String(meta.max);
    slider.step = String(meta.step);
    slider.value = String(entry.value);
    slider.oninput = () => {
      entry.value = parseFloat(slider.value);
      valEl.textContent = entry.available ? `${entry.value} ${meta.unit}` : "N/A";
      lastResolved = resolver.process(buildSimSnapshot(), simClockMs);
      syncPreviewCombo(true);
    };

    const chkLabel = document.createElement("label");
    chkLabel.className = "inline-check";
    const chk = document.createElement("input");
    chk.type = "checkbox";
    chk.checked = entry.available;
    chk.onchange = () => {
      entry.available = chk.checked;
      card.classList.toggle("na", !entry.available);
      valEl.textContent = entry.available ? `${entry.value} ${meta.unit}` : "N/A";
      lastResolved = resolver.process(buildSimSnapshot(), simClockMs);
      syncPreviewCombo(true);
    };
    const chkSpan = document.createElement("span");
    chkSpan.textContent = t("tray.simAvail");
    chkLabel.append(chk, chkSpan);

    card.append(top, keyEl, slider, chkLabel);
    grid.appendChild(card);
  }
}

function applySimScenario(scenario: string): void {
  const setVal = (key: string, value: number, available: boolean) => {
    simMetrics[key] = { value, available };
  };
  if (scenario === "low") {
    setVal("cpu.usage", 18, true);
    setVal("gpu.usage", 12, true);
    setVal("mem.usage", 45, true);
    setVal("disk.usage", 5, true);
    setVal("net.speed", 2.0, true);
    setVal("temp.cpu", 48, true);
    setVal("temp.gpu", 44, false);
    setVal("fan.cpu", 1200, false);
    setVal("fan.sys", 900, false);
    setVal("battery.level", 88, false);
  } else if (scenario === "gaming") {
    setVal("cpu.usage", 76, true);
    setVal("gpu.usage", 88, true);
    setVal("mem.usage", 82, true);
    setVal("disk.usage", 36, true);
    setVal("net.speed", 24, true);
    setVal("temp.cpu", 74, true);
    setVal("temp.gpu", 76, true);
    setVal("fan.cpu", 2600, true);
    setVal("fan.sys", 1900, true);
    setVal("battery.level", 75, true);
  } else if (scenario === "hot_alert") {
    setVal("temp.cpu", 86, true);
    setVal("temp.gpu", 85, true);
    setVal("cpu.usage", 68, true);
  } else if (scenario === "fan_alert") {
    setVal("fan.cpu", 3800, true);
    setVal("fan.sys", 2800, true);
    setVal("temp.cpu", 62, true);
  } else if (scenario === "no_sensors") {
    setVal("temp.cpu", 55, false);
    setVal("temp.gpu", 55, false);
    setVal("fan.cpu", 1600, false);
    setVal("fan.sys", 1200, false);
    setVal("battery.level", 65, false);
    setVal("cpu.usage", 66, true);
    setVal("mem.usage", 72, true);
  } else if (scenario === "mem_alert") {
    setVal("mem.usage", 95, true);
    setVal("temp.cpu", 58, true);
  }

  renderSimMetricsGrid();
  stepSimulationTick(1000);
  showToast(t("toast.simScenario", { scenario }));
}

// ==================== RIGHT COLUMN: META, FREE WIRING & EXPORT ====================

function onBindingProfileEdited(): void {
  bindingProfile.id = "custom";
  bindingProfile.name = t("preset.custom");
  resolver.setProfile(bindingProfile);
  cachedBuildResult = null;
  lastResolved = resolver.process(buildSimSnapshot(), simClockMs);
  renderPresetsList();
  syncPreviewCombo(true);
  refreshExportSummary();
}

function presetSummaryLine(id: string, fallbackMode: string): string {
  if (id === "daily_balanced") return t("tray.presetSubDaily");
  if (id === "gaming_ai") return t("tray.presetSubGaming");
  if (id === "quiet_office") return t("tray.presetSubQuiet");
  return fallbackMode;
}

function renderPresetsList(): void {
  const row = el("presets-row");
  row.innerHTML = "";
  const presets = getPresetProfiles();
  for (const preset of presets) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "preset-btn" + (bindingProfile.id === preset.id ? " active" : "");

    const displayName = presetName(preset.id, preset.name);
    const tEl = document.createElement("div");
    tEl.className = "preset-btn-title";
    tEl.textContent = displayName;
    const s = document.createElement("div");
    s.className = "preset-btn-sub";
    s.textContent = presetSummaryLine(preset.id, preset.tray_mode);
    btn.append(tEl, s);

    btn.onclick = () => {
      bindingProfile = getPresetById(preset.id);
      resolver.setProfile(bindingProfile);
      cachedBuildResult = null;
      syncBindingsControlsFromProfile();
      lastResolved = resolver.process(buildSimSnapshot(), simClockMs);
      syncPreviewCombo(true);
      refreshExportSummary();
      showToast(t("toast.presetSwitched", { name: displayName }));
    };
    row.appendChild(btn);
  }
}

function syncStudioPinnedFields(): void {
  const isPinned = el<HTMLSelectElement>("bind-tray-mode").value === "PINNED";
  el("wrap-pinned-state").classList.toggle("hidden", !isPinned);
  el("wrap-pinned-fill").classList.toggle("hidden", !isPinned);
}

function syncStudioPinnedFillLabel(level: number): void {
  const lvl = Math.max(0, Math.min(8, Math.round(level)));
  const pct = Math.round((lvl / 8) * 100);
  el("bind-pinned-fill-val").textContent = `${lvl}/8 · ${pct}%`;
}

function syncBindingsControlsFromProfile(): void {
  renderPresetsList();

  const normMode: TrayMode = bindingProfile.tray_mode === "PINNED" ? "PINNED" : "AUTO_PARALLEL";
  el<HTMLSelectElement>("bind-tray-mode").value = normMode;
  el<HTMLSelectElement>("bind-pinned-state").value = bindingProfile.pinned_state;
  const pinLvl = Math.max(0, Math.min(8, Math.round(bindingProfile.pinned_fill_level ?? 4)));
  el<HTMLInputElement>("bind-pinned-fill-level").value = String(pinLvl);
  syncStudioPinnedFillLabel(pinLvl);
  syncStudioPinnedFields();

  const b = bindingProfile.tray_bindings.body_anim;
  fillMetricSelect(el<HTMLSelectElement>("body-metric"), false, b.metric);
  fillMetricSelect(el<HTMLSelectElement>("body-fallback"), true, b.fallback ?? "");
  el<HTMLInputElement>("body-lvl0").value = String(b.levels[0]);
  el<HTMLInputElement>("body-lvl1").value = String(b.levels[1]);
  el<HTMLInputElement>("body-fps0").value = String(b.fps_range[0]);
  el<HTMLInputElement>("body-fps1").value = String(b.fps_range[1]);

  const m = bindingProfile.tray_bindings.mood_tint;
  el<HTMLInputElement>("mood-enabled").checked = m.enabled;
  fillMetricSelect(el<HTMLSelectElement>("mood-metric"), false, m.metric);
  fillMetricSelect(el<HTMLSelectElement>("mood-fallback"), true, m.fallback ?? "");
  el<HTMLInputElement>("mood-lvl0").value = String(m.levels[0]);
  el<HTMLInputElement>("mood-lvl1").value = String(m.levels[1]);

  if (!bindingProfile.tray_bindings.fill_gauge) {
    bindingProfile.tray_bindings.fill_gauge = {
      style: "backdrop",
      metric: "mem.usage",
      fallback: null,
      color: "#36d7cf",
      range: [0, 100]
    };
  }
  const fg = bindingProfile.tray_bindings.fill_gauge;
  el<HTMLSelectElement>("fill-style").value = fg.style;
  const hex = normalizeHexColor(fg.color);
  el<HTMLInputElement>("fill-color").value = hex;
  el("fill-color-hex").textContent = hex;
  fillMetricSelect(el<HTMLSelectElement>("fill-metric"), false, fg.metric);
  fillMetricSelect(el<HTMLSelectElement>("fill-fallback"), true, fg.fallback ?? "");
  el<HTMLInputElement>("fill-range0").value = String(fg.range[0]);
  el<HTMLInputElement>("fill-range1").value = String(fg.range[1]);
}

function getOrBuildPackResult(): BuiltPackV2Result {
  if (!cachedBuildResult) {
    cachedBuildResult = buildPackV2Zip(packMeta, bakedStates, bindingProfile);
  }
  return cachedBuildResult;
}

function refreshExportSummary(): void {
  const built = getOrBuildPackResult();
  const totalFrames = getTotalFrameCount();
  const kb = (built.zipBytes.length / 1024).toFixed(1);
  el("export-stats").textContent = t("tray.exportStats", {
    frames: totalFrames,
    files: built.files.size,
    kb
  });
  el("manifest-preview").textContent = built.manifestJson;
}

function doExportZip(): void {
  const built = getOrBuildPackResult();
  const safeId = packMeta.id.trim().replace(/[^a-zA-Z0-9_-]/g, "_") || "custom_sprite_v2";
  triggerZipDownload(safeId, built.zipBytes);
  showToast(t("toast.exportedZip", { id: safeId, kb: (built.zipBytes.length / 1024).toFixed(1) }));
}

async function doExportDirectory(): Promise<void> {
  try {
    const built = getOrBuildPackResult();
    const count = await exportPackToDirectory(built.files);
    showToast(t("toast.exportedDir", { count }));
  } catch (err) {
    const raw = err instanceof Error ? err.message : String(err);
    showToast(localizeErrorMessage(raw));
  }
}

function applyLanguage(lang: StudioLang): void {
  const normalized = setLang(lang);
  el("btn-lang-zh").classList.toggle("active", normalized === "zh-CN");
  el("btn-lang-en").classList.toggle("active", normalized === "en-US");
  applyDomTranslations(document);

  el("btn-play-pause").textContent = isPlaying ? t("tray.playPause") : t("tray.playResume");

  const metaNameInp = el<HTMLInputElement>("meta-name");
  if (
    metaNameInp.value === "PulseSprite水滴 (Studio 创作)" ||
    metaNameInp.value === "Aqua Droplet (Studio)"
  ) {
    packMeta.name = t("tray.metaDefaultName");
    metaNameInp.value = packMeta.name;
    cachedBuildResult = null;
  }

  updateHeaderBadges();
  renderLv0Templates();
  renderAllStatesStrips();
  renderLv3Frames();
  renderSimMetricsGrid();
  syncBindingsControlsFromProfile();
  drawCurrentPreviewFrame();
  refreshExportSummary();

  if (lv1SourceImage) {
    runLv1Revival(false);
  }
  if (lv2SourceFile) {
    void processLv2Source();
  }
  sceneEditor?.onLanguageChanged();
}

function bindEvents(): void {
  el("btn-lang-zh").onclick = () => applyLanguage("zh-CN");
  el("btn-lang-en").onclick = () => applyLanguage("en-US");

  // Level tabs
  document.querySelectorAll<HTMLButtonElement>(".level-tab").forEach((btn) => {
    btn.onclick = () => {
      const lvl = btn.dataset.level as "lv0" | "lv1" | "lv2" | "lv3";
      switchLevel(lvl);
    };
  });

  // Workspace mode & Scene Topbar actions
  el("btn-ws-scene").onclick = () => setWorkspaceMode("scene");
  el("btn-ws-tray").onclick = () => setWorkspaceMode("tray");
  el("btn-new-scene").onclick = () => sceneEditor?.openStartModal();
  el("btn-open-export").onclick = () => sceneEditor?.openExportModal();

  // Topbar tray actions
  el("btn-reset-default").onclick = () => {
    selectedTemplateId = templates[0].id;
    bakedStates = bakePixelSafeTrayStates(templates[0].base16);
    bindingProfile = getPresetById("daily_balanced");
    resolver.setProfile(bindingProfile);
    syncBindingsControlsFromProfile();
    renderLv0Templates();
    markPackDirty();
    showToast(t("toast.resetDefault"));
  };
  el("btn-export-zip-top").onclick = doExportZip;
  el("btn-export-dir-top").onclick = () => void doExportDirectory();
  el("btn-export-zip").onclick = doExportZip;
  el("btn-export-dir").onclick = () => void doExportDirectory();

  el("btn-copy-manifest").onclick = async () => {
    const built = getOrBuildPackResult();
    try {
      await navigator.clipboard.writeText(built.manifestJson);
      showToast(t("toast.copiedManifest"));
    } catch {
      showToast(t("toast.copyUnavailable"));
    }
  };

  // Lv 1 dropzone & controls
  const lv1Drop = el("lv1-dropzone");
  const lv1Input = el<HTMLInputElement>("lv1-file-input");
  lv1Drop.ondragover = (e) => {
    e.preventDefault();
    lv1Drop.classList.add("dragover");
  };
  lv1Drop.ondragleave = () => lv1Drop.classList.remove("dragover");
  lv1Drop.ondrop = (e) => {
    e.preventDefault();
    lv1Drop.classList.remove("dragover");
    const file = e.dataTransfer?.files[0];
    if (file) void handleLv1File(file);
  };
  lv1Input.onchange = () => {
    const file = lv1Input.files?.[0];
    if (file) void handleLv1File(file);
    lv1Input.value = "";
  };
  el("btn-lv1-demo").onclick = () => {
    lv1SourceImage = buildDemoMascotImage();
    runLv1Revival(true);
  };

  el<HTMLSelectElement>("lv1-bg-mode").onchange = (e) => {
    lv1Options.bgMode = (e.target as HTMLSelectElement).value as RevivalOptions["bgMode"];
    runLv1Revival(true);
  };
  el<HTMLSelectElement>("lv1-scaling-mode").onchange = (e) => {
    lv1Options.scalingMode = (e.target as HTMLSelectElement).value as RevivalOptions["scalingMode"];
    runLv1Revival(true);
  };
  el<HTMLInputElement>("lv1-tolerance").oninput = (e) => {
    const val = parseInt((e.target as HTMLInputElement).value, 10) || 0;
    lv1Options.tolerance = val;
    el("lv1-tolerance-val").textContent = String(val);
    runLv1Revival(true);
  };
  el<HTMLInputElement>("lv1-add-outline").onchange = (e) => {
    lv1Options.addOutline = (e.target as HTMLInputElement).checked;
    runLv1Revival(true);
  };

  // Lv 2 dropzone & controls
  const lv2Drop = el("lv2-dropzone");
  const lv2Input = el<HTMLInputElement>("lv2-file-input");
  lv2Drop.ondragover = (e) => {
    e.preventDefault();
    lv2Drop.classList.add("dragover");
  };
  lv2Drop.ondragleave = () => lv2Drop.classList.remove("dragover");
  lv2Drop.ondrop = (e) => {
    e.preventDefault();
    lv2Drop.classList.remove("dragover");
    const file = e.dataTransfer?.files[0];
    if (file) {
      lv2SourceFile = file;
      void processLv2Source();
    }
  };
  lv2Input.onchange = () => {
    const file = lv2Input.files?.[0];
    if (file) {
      lv2SourceFile = file;
      void processLv2Source();
    }
    lv2Input.value = "";
  };
  el<HTMLSelectElement>("lv2-import-mode").onchange = (e) => {
    const isSheet = (e.target as HTMLSelectElement).value === "spritesheet";
    el("lv2-sheet-params").classList.toggle("hidden", !isSheet);
    if (lv2SourceFile) void processLv2Source();
  };
  ["lv2-cols", "lv2-rows", "lv2-default-ms", "lv2-max-frames", "lv2-add-outline"].forEach((id) => {
    el(id).onchange = () => {
      if (lv2SourceFile) void processLv2Source();
    };
  });
  el("btn-lv2-apply").onclick = () => {
    if (lv2DecodedFrames.length === 0) return;
    const targetState = el<HTMLSelectElement>("lv2-target-state").value as TrayStateName;
    bakedStates[targetState] = lv2DecodedFrames.map((f) => makeMultiSizeFrame(f.image, f.ms));
    lv3ActiveState = targetState;
    markPackDirty();
    showToast(t("toast.lv2Applied", { count: lv2DecodedFrames.length, state: targetState }));
  };

  // Lv 3 batch & single-frame replace
  el("btn-lv3-batch-add").onclick = () => el<HTMLInputElement>("lv3-batch-input").click();
  el<HTMLInputElement>("lv3-batch-input").onchange = async (e) => {
    const files = Array.from((e.target as HTMLInputElement).files ?? []);
    if (files.length === 0) return;
    for (const file of files) {
      const rgba = await decodeFileToRgba(file);
      const res = preprocessSingleImage(rgba, {
        ...lv1Options,
        bgMode: "none"
      });
      bakedStates[lv3ActiveState].push(makeMultiSizeFrame(res.base16, 450));
    }
    (e.target as HTMLInputElement).value = "";
    markPackDirty();
    showToast(t("toast.lv3Appended", { state: lv3ActiveState, count: files.length }));
  };
  el<HTMLInputElement>("lv3-replace-input").onchange = async (e) => {
    const file = (e.target as HTMLInputElement).files?.[0];
    if (!file || lv3ReplaceIdx === null) return;
    const rgba = await decodeFileToRgba(file);
    const res = preprocessSingleImage(rgba, { ...lv1Options, bgMode: "none" });
    const target = bakedStates[lv3ActiveState][lv3ReplaceIdx];
    if (target) {
      bakedStates[lv3ActiveState][lv3ReplaceIdx] = makeMultiSizeFrame(res.base16, target.ms);
      markPackDirty();
      showToast(t("toast.lv3Replaced", { state: lv3ActiveState, idx: lv3ReplaceIdx + 1 }));
    }
    lv3ReplaceIdx = null;
    (e.target as HTMLInputElement).value = "";
  };

  // Center column preview controls
  document.querySelectorAll<HTMLButtonElement>("#size-selector button").forEach((btn) => {
    btn.onclick = () => {
      document.querySelectorAll<HTMLButtonElement>("#size-selector button").forEach((b) =>
        b.classList.remove("active")
      );
      btn.classList.add("active");
      displaySize = Number(btn.dataset.size) as PreviewDisplaySize;
      syncPreviewCombo(false);
    };
  });
  el("btn-zoom-grid").onclick = () => {
    showZoomGrid = !showZoomGrid;
    el("btn-zoom-grid").classList.toggle("active", showZoomGrid);
    el("zoom-stage").classList.toggle("show-grid", showZoomGrid);
    drawCurrentPreviewFrame();
  };
  el("btn-zoom-bg").onclick = () => {
    zoomBgTheme = zoomBgTheme === "dark" ? "light" : "dark";
    const stage = el("zoom-stage");
    stage.classList.toggle("dark", zoomBgTheme === "dark");
    stage.classList.toggle("light", zoomBgTheme === "light");
  };
  el("btn-play-pause").onclick = () => {
    isPlaying = !isPlaying;
    el("btn-play-pause").textContent = isPlaying ? t("tray.playPause") : t("tray.playResume");
    scheduleNextAnimTick();
  };
  el("btn-step-frame").onclick = () => {
    if (currentCompositedFrames.length === 0) return;
    previewFrameIdx = (previewFrameIdx + 1) % currentCompositedFrames.length;
    drawCurrentPreviewFrame();
  };

  el<HTMLSelectElement>("preview-lock-mode").onchange = (e) => {
    previewLockMode = (e.target as HTMLSelectElement).value as "auto" | "manual";
    el("preview-manual-wrap").classList.toggle("hidden", previewLockMode !== "manual");
    syncPreviewCombo(false);
  };
  el<HTMLSelectElement>("preview-manual-state").onchange = (e) => {
    manualState = (e.target as HTMLSelectElement).value as TrayStateName;
    syncPreviewCombo(false);
  };
  el<HTMLSelectElement>("preview-manual-mood").onchange = (e) => {
    manualMood = (e.target as HTMLSelectElement).value as MoodTintLevel;
    syncPreviewCombo(false);
  };
  el<HTMLSelectElement>("preview-manual-fill-style").onchange = (e) => {
    manualFillStyle = (e.target as HTMLSelectElement).value as FillStyle;
    syncPreviewCombo(false);
  };
  el<HTMLInputElement>("preview-manual-fill-level").oninput = (e) => {
    manualFillLevel = Math.max(0, Math.min(8, parseInt((e.target as HTMLInputElement).value, 10) || 0));
    el("preview-manual-fill-level-val").textContent = `${manualFillLevel}/8`;
    syncPreviewCombo(false);
  };
  el<HTMLInputElement>("preview-manual-fill-color").oninput = (e) => {
    manualFillColor = normalizeHexColor((e.target as HTMLInputElement).value);
    el("preview-manual-fill-color-hex").textContent = manualFillColor;
    syncPreviewCombo(false);
  };

  // Simulator scenario buttons
  document.querySelectorAll<HTMLButtonElement>(".sim-scenarios button[data-scenario]").forEach((btn) => {
    btn.onclick = () => {
      const sc = btn.dataset.scenario;
      if (sc) applySimScenario(sc);
    };
  });
  el("btn-sim-step").onclick = () => {
    stepSimulationTick(1000);
    showToast(t("toast.simStep", { sec: Math.round(simClockMs / 1000) }));
  };

  // Right column Pack Meta
  el<HTMLInputElement>("meta-id").oninput = (e) => {
    packMeta.id = (e.target as HTMLInputElement).value;
    cachedBuildResult = null;
    updateHeaderBadges();
    refreshExportSummary();
  };
  el<HTMLInputElement>("meta-name").oninput = (e) => {
    packMeta.name = (e.target as HTMLInputElement).value;
    cachedBuildResult = null;
    refreshExportSummary();
  };
  el<HTMLInputElement>("meta-author").oninput = (e) => {
    packMeta.author = (e.target as HTMLInputElement).value;
    cachedBuildResult = null;
    refreshExportSummary();
  };
  el<HTMLInputElement>("meta-macos-template").onchange = (e) => {
    packMeta.macosTemplate = (e.target as HTMLInputElement).checked;
    cachedBuildResult = null;
    refreshExportSummary();
  };

  // Right column 3-Channel Free Wiring bindings
  el<HTMLSelectElement>("bind-tray-mode").onchange = (e) => {
    bindingProfile.tray_mode = (e.target as HTMLSelectElement).value as TrayMode;
    syncStudioPinnedFields();
    onBindingProfileEdited();
  };
  el<HTMLSelectElement>("bind-pinned-state").onchange = (e) => {
    bindingProfile.pinned_state = (e.target as HTMLSelectElement).value as TrayStateName;
    onBindingProfileEdited();
  };
  el<HTMLInputElement>("bind-pinned-fill-level").oninput = (e) => {
    const lvl = Math.max(0, Math.min(8, parseInt((e.target as HTMLInputElement).value, 10) || 0));
    bindingProfile.pinned_fill_level = lvl;
    syncStudioPinnedFillLabel(lvl);
    onBindingProfileEdited();
  };

  const wireInput = (id: string, handler: (val: string, checked: boolean) => void) => {
    const node = el<HTMLInputElement | HTMLSelectElement>(id);
    node.onchange = () => handler(node.value, (node as HTMLInputElement).checked);
  };
  wireInput("body-metric", (v) => {
    bindingProfile.tray_bindings.body_anim.metric = v;
    onBindingProfileEdited();
  });
  wireInput("body-fallback", (v) => {
    bindingProfile.tray_bindings.body_anim.fallback = v || null;
    onBindingProfileEdited();
  });
  wireInput("body-lvl0", (v) => {
    bindingProfile.tray_bindings.body_anim.levels[0] = parseFloat(v) || 0;
    onBindingProfileEdited();
  });
  wireInput("body-lvl1", (v) => {
    bindingProfile.tray_bindings.body_anim.levels[1] = parseFloat(v) || 0;
    onBindingProfileEdited();
  });
  wireInput("body-fps0", (v) => {
    bindingProfile.tray_bindings.body_anim.fps_range[0] = Math.min(4, Math.max(0.5, parseFloat(v) || 0.5));
    onBindingProfileEdited();
  });
  wireInput("body-fps1", (v) => {
    bindingProfile.tray_bindings.body_anim.fps_range[1] = Math.min(4, Math.max(0.5, parseFloat(v) || 4.0));
    onBindingProfileEdited();
  });

  wireInput("mood-enabled", (_v, c) => {
    bindingProfile.tray_bindings.mood_tint.enabled = c;
    onBindingProfileEdited();
  });
  wireInput("mood-metric", (v) => {
    bindingProfile.tray_bindings.mood_tint.metric = v;
    onBindingProfileEdited();
  });
  wireInput("mood-fallback", (v) => {
    bindingProfile.tray_bindings.mood_tint.fallback = v || null;
    onBindingProfileEdited();
  });
  wireInput("mood-lvl0", (v) => {
    bindingProfile.tray_bindings.mood_tint.levels[0] = parseFloat(v) || 0;
    onBindingProfileEdited();
  });
  wireInput("mood-lvl1", (v) => {
    bindingProfile.tray_bindings.mood_tint.levels[1] = parseFloat(v) || 0;
    onBindingProfileEdited();
  });

  wireInput("fill-style", (v) => {
    bindingProfile.tray_bindings.fill_gauge.style = v as FillStyle;
    onBindingProfileEdited();
  });
  el<HTMLInputElement>("fill-color").oninput = (e) => {
    const hex = normalizeHexColor((e.target as HTMLInputElement).value);
    bindingProfile.tray_bindings.fill_gauge.color = hex;
    el("fill-color-hex").textContent = hex;
    onBindingProfileEdited();
  };
  wireInput("fill-metric", (v) => {
    const fg = bindingProfile.tray_bindings.fill_gauge;
    const prevKey = `${fg.range[0]},${fg.range[1]}`;
    fg.metric = v;
    if (prevKey === "0,100" || prevKey === "40,90" || prevKey === "800,3500") {
      const def = defaultFillRangeForMetric(v);
      fg.range = def;
      el<HTMLInputElement>("fill-range0").value = String(def[0]);
      el<HTMLInputElement>("fill-range1").value = String(def[1]);
    }
    onBindingProfileEdited();
  });
  wireInput("fill-fallback", (v) => {
    bindingProfile.tray_bindings.fill_gauge.fallback = v || null;
    onBindingProfileEdited();
  });
  wireInput("fill-range0", (v) => {
    const parsed = parseFloat(v);
    bindingProfile.tray_bindings.fill_gauge.range[0] = Number.isFinite(parsed) ? parsed : 0;
    onBindingProfileEdited();
  });
  wireInput("fill-range1", (v) => {
    const parsed = parseFloat(v);
    bindingProfile.tray_bindings.fill_gauge.range[1] = Number.isFinite(parsed) ? parsed : 100;
    onBindingProfileEdited();
  });
}

function init(): void {
  renderLv0Templates();
  renderAllStatesStrips();
  renderLv3Frames();
  renderSimMetricsGrid();
  syncBindingsControlsFromProfile();

  sceneEditor = new SceneEditorController({
    simMetrics,
    packMeta,
    bindingProfile,
    decodeFileToRgba,
    decodePngBytes: decodePngBytesInBrowser,
    decodeApngFrames: decodeApngFramesInBrowser,
    showToast,
    onSyncHeader: updateHeaderBadges,
    onApplyLoadedPack: (meta, loadedBindings) => {
      packMeta.id = meta.id;
      packMeta.name = meta.name;
      packMeta.author = meta.author;
      packMeta.macosTemplate = meta.macosTemplate;
      el<HTMLInputElement>("meta-id").value = packMeta.id;
      el<HTMLInputElement>("meta-name").value = packMeta.name;
      el<HTMLInputElement>("meta-author").value = packMeta.author;
      el<HTMLInputElement>("meta-macos-template").checked = packMeta.macosTemplate;
      if (loadedBindings) {
        Object.assign(bindingProfile, JSON.parse(JSON.stringify(loadedBindings)) as BindingProfile);
        resolver.setProfile(bindingProfile);
        syncBindingsControlsFromProfile();
      }
      cachedBuildResult = null;
      updateHeaderBadges();
      refreshExportSummary();
    }
  });
  sceneEditor.bindEvents();
  sceneEditor.renderAll();
  setWorkspaceMode("scene");
  sceneEditor.openStartModal();

  refreshExportSummary();
  bindEvents();
  applyLanguage(getLang());
  syncPreviewCombo(false);

  // Smooth ~30fps preview loop for multi-layer Scene Stage (supports up to 15 FPS stages)
  window.setInterval(() => {
    if (workspaceMode === "scene" && sceneEditor) {
      sceneEditor.tick(performance.now());
    }
  }, 33);

  // 1000ms simulation telemetry tick for live hysteresis & rotation preview
  window.setInterval(() => {
    if (previewLockMode === "auto") {
      stepSimulationTick(1000);
    }
  }, 1000);

  // Touch setPixel reference check in demo helper if needed (clean compile guaranteed)
  void setPixel;
}

init();
