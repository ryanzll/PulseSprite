import {
  decodeGif,
  inspectSpriteSheetCells,
  sliceSpriteSheetCells,
  type DecodedFrame
} from "./core/animDecoder.ts";
import { createRgba } from "./core/builtinProps.ts";
import { ScenePreviewEngine } from "./core/sceneCompositor.ts";
import {
  bakeFallbackTrayFromScene,
  createBlankSceneDef,
  getBuiltinSceneAssets,
  getStarterSceneTemplates,
  makeTintLayerDef,
  resolveLayerFpsRange,
  type CompositeRuleDef,
  type LayerPlaybackMode,
  type LayerStageDef,
  type SceneDef,
  type SceneLayerDef,
  type TintPalette,
  type TintStopDef
} from "./core/sceneTypes.ts";
import { computeRatio, type SimSnapshotMap } from "./core/resolverPreview.ts";
import { DEFAULT_REVIVAL_OPTIONS, preprocessSingleImage } from "./core/singleImageRevival.ts";
import {
  STANDARD_METRICS,
  type BindingProfile,
  type RgbaBuffer
} from "./core/types.ts";
import {
  buildPackV2Zip,
  exportPackToDirectory,
  triggerZipDownload,
  type BuiltPackV2Result,
  type PackMeta
} from "./core/zipExporter.ts";
import { importPackFromFileMap, importPackV2Zip } from "./core/zipImporter.ts";
import {
  builtinAssetName,
  localizeErrorMessage,
  metricLabel,
  sceneTemplateDesc,
  sceneTemplateName,
  t,
  tintPaletteLabel
} from "./i18n.ts";

export interface SceneEditorHost {
  simMetrics: Record<string, { value: number; available: boolean }>;
  packMeta: PackMeta;
  bindingProfile: BindingProfile;
  decodeFileToRgba: (file: File) => Promise<RgbaBuffer>;
  decodePngBytes: (bytes: Uint8Array) => Promise<RgbaBuffer>;
  decodeApngFrames: (bytes: Uint8Array) => Promise<DecodedFrame[]>;
  showToast: (msg: string) => void;
  onSyncHeader: () => void;
  onApplyLoadedPack: (meta: PackMeta, bindings?: BindingProfile) => void;
}

type VisMode = "always" | "gte" | "lte" | "range" | "composite";
type AssetCategory = "all" | "character" | "effect" | "prop";
type SpriteSheetTarget =
  | { kind: "append_layer" }
  | { kind: "append_stage"; stageIdx: number };

const TINT_PALETTE_IDS: TintPalette[] = [
  "none",
  "thermal",
  "cool_blue",
  "neon_purple",
  "alert_red",
  "eco_green",
  "custom"
];

function el<T extends HTMLElement>(id: string): T {
  const node = document.getElementById(id);
  if (!node) throw new Error(`Missing DOM element #${id}`);
  return node as T;
}

function drawRgbaBuf(canvas: HTMLCanvasElement, img: RgbaBuffer): void {
  if (canvas.width !== img.width || canvas.height !== img.height) {
    canvas.width = img.width;
    canvas.height = img.height;
  }
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  ctx.putImageData(new ImageData(new Uint8ClampedArray(img.data), img.width, img.height), 0, 0);
}

function fitFrameToBox(src: RgbaBuffer, maxW: number, maxH: number): RgbaBuffer {
  if (src.width <= maxW && src.height <= maxH) return src;
  const scale = Math.min(maxW / Math.max(1, src.width), maxH / Math.max(1, src.height));
  const dw = Math.max(1, Math.round(src.width * scale));
  const dh = Math.max(1, Math.round(src.height * scale));
  const out = createRgba(dw, dh);
  for (let y = 0; y < dh; y++) {
    const sy = Math.min(src.height - 1, Math.floor((y * src.height) / dh));
    for (let x = 0; x < dw; x++) {
      const sx = Math.min(src.width - 1, Math.floor((x * src.width) / dw));
      const si = (sy * src.width + sx) * 4;
      const di = (y * dw + x) * 4;
      out.data[di] = src.data[si];
      out.data[di + 1] = src.data[si + 1];
      out.data[di + 2] = src.data[si + 2];
      out.data[di + 3] = src.data[si + 3];
    }
  }
  return out;
}

function subsampleSceneFrames(
  decoded: DecodedFrame[],
  maxFrames = 12
): { rgba: RgbaBuffer; ms: number }[] {
  if (decoded.length === 0) return [];
  if (decoded.length <= maxFrames) {
    return decoded.map((f) => ({ rgba: f.image, ms: Math.max(80, f.ms) }));
  }
  const totalMs = decoded.reduce((a, b) => a + Math.max(80, b.ms), 0);
  const avgMs = Math.max(80, Math.round(totalMs / maxFrames));
  const out: { rgba: RgbaBuffer; ms: number }[] = [];
  const step = decoded.length / maxFrames;
  for (let i = 0; i < maxFrames; i++) {
    const idx = Math.min(decoded.length - 1, Math.floor(i * step));
    out.push({ rgba: decoded[idx].image, ms: avgMs });
  }
  return out;
}

function metricShortLabel(key: string | null): string {
  if (!key) return t("sc.layerStatic");
  return metricLabel(key);
}

function inferVisMode(layer: SceneLayerDef): VisMode {
  if (layer.only_when_composite) return "composite";
  if (layer.visible_gte !== null && layer.visible_lte !== null) return "range";
  if (layer.visible_gte !== null) return "gte";
  if (layer.visible_lte !== null) return "lte";
  return "always";
}

function summarizeLayer(layer: SceneLayerDef, allLayers: SceneLayerDef[] = []): string {
  const parts: string[] = [];
  if (!layer.enabled) {
    parts.push(t("sc.layerHidden"));
  }
  if ((layer.kind ?? "sprite") === "tint") {
    const tid = (layer.target_layer_id ?? "").trim();
    const targetName =
      !tid || tid === "__all__"
        ? t("sc.tintTargetAll")
        : allLayers.find((l) => l.id === tid)?.name ?? tid;
    const m = layer.metric || layer.tint_metric;
    const metricText = m ? metricShortLabel(m) : t("sc.tintBindNone");
    parts.push(t("sc.layerTintTargetSummary", { target: targetName, metric: metricText }));
    return parts.join(" · ");
  }
  if (!layer.enabled) {
    // Hidden status already pushed above
  } else if (layer.only_when_composite) {
    parts.push(t("sc.layerComp"));
  } else if (!layer.metric) {
    if (layer.frames.length === 0) {
      parts.push(t("sc.layerUnboundEmpty"));
    } else {
      parts.push(layer.frames.length > 1 ? t("sc.layerLoop") : t("sc.layerStatic"));
    }
  } else if (layer.playback === "stage_anim") {
    parts.push(t("sc.layerStageSummary", { metric: metricShortLabel(layer.metric), count: layer.stages.length }));
  } else {
    const modeLabel =
      layer.playback === "speed"
        ? t("sc.layerModeSpeed")
        : layer.playback === "level_frame"
          ? t("sc.layerModeLevel")
          : t("sc.layerModeLoop");
    parts.push(t("sc.layerModeSummary", { metric: metricShortLabel(layer.metric), mode: modeLabel }));
  }
  if (layer.tint_palette !== "none") parts.push(t("sc.layerTagTint"));
  if (layer.opacity_metric) parts.push(t("sc.layerTagOpacity"));
  if (layer.frames.length > 0 || layer.metric !== null) {
    parts.push(t("sc.layerTagFrames", { count: layer.frames.length }));
  }
  return parts.join(" · ");
}

export class SceneEditorController {
  private templates = getStarterSceneTemplates();
  private assets = getBuiltinSceneAssets();
  private engine = new ScenePreviewEngine();
  private tplPreviewEngine = new ScenePreviewEngine();

  private sceneDef: SceneDef;
  private layerFrames = new Map<string, { rgba: RgbaBuffer; ms: number }[]>();
  private flatFramesBackup = new Map<string, { rgba: RgbaBuffer; ms: number }[]>();
  private selectedLayerId = "";
  private selectedStageIdx: number | null = 0;
  private selectedTemplateId = "blank";
  private inspectorTab: "layer" | "composite" = "layer";
  private activeAssetCategory: AssetCategory = "all";
  private zoomMode: "auto" | "3" | "4" | "5" = "auto";
  private stageTheme: "dark" | "light" = "dark";
  private stageGrid = true;
  private playing = true;
  private allMetricsOpen = false;
  private lastTickMs = performance.now();
  private lastBuild: BuiltPackV2Result | null = null;
  private dirty = true;

  private activeStageUploadIdx = 0;

  // Stage dragging state
  private draggingLayer = false;
  private dragStartClientX = 0;
  private dragStartClientY = 0;
  private dragOrigX = 0;
  private dragOrigY = 0;

  // Godot-style SpriteSheet modal state
  private ssTarget: SpriteSheetTarget = { kind: "append_layer" };
  private ssSourceImg: RgbaBuffer | null = null;
  private ssCols = 4;
  private ssRows = 1;
  private ssFps = 5;
  private ssCropUnion = true;
  private ssCellW = 16;
  private ssCellH = 16;
  private ssGridScale = 2;
  private ssNonEmpty: boolean[] = [];
  private ssSelected: number[] = [];
  private ssLastClickedIdx: number | null = null;
  private ssPreviewIdx = 0;
  private ssPreviewAccMs = 0;
  private ssPreviewFrames: RgbaBuffer[] = [];

  private host: SceneEditorHost;

  constructor(host: SceneEditorHost) {
    this.host = host;
    this.sceneDef = createBlankSceneDef(64, 64);
  }

  private cloneFrameList(list: { rgba: RgbaBuffer; ms: number }[]): { rgba: RgbaBuffer; ms: number }[] {
    return list.map((f) => ({
      ms: f.ms,
      rgba: { width: f.rgba.width, height: f.rgba.height, data: new Uint8ClampedArray(f.rgba.data) }
    }));
  }

  private cloneLayerFrames(
    src: Map<string, { rgba: RgbaBuffer; ms: number }[]>
  ): Map<string, { rgba: RgbaBuffer; ms: number }[]> {
    const out = new Map<string, { rgba: RgbaBuffer; ms: number }[]>();
    for (const [k, list] of src.entries()) {
      out.set(k, this.cloneFrameList(list));
    }
    return out;
  }

  private getEffectiveScale(): number {
    if (this.zoomMode !== "auto") return Number(this.zoomMode) || 4;
    const w = this.sceneDef.width;
    if (w <= 64) return 5;
    if (w <= 96) return 4;
    if (w <= 160) return 3;
    return 2;
  }

  private markDirty(): void {
    this.dirty = true;
    this.lastBuild = null;
    this.refreshExport();
    this.renderStage(0);
    this.host.onSyncHeader();
  }

  private getExportBlockReason(): string | null {
    if (this.sceneDef.layers.length === 0) {
      return t("modal.exportEmptyWarn");
    }
    for (const l of this.sceneDef.layers) {
      if ((l.kind ?? "sprite") !== "tint" && l.frames.length === 0) {
        return t("modal.exportNoFramesWarn", { name: l.name });
      }
    }
    return null;
  }

  public getBuiltPack(): BuiltPackV2Result {
    if (!this.lastBuild || this.dirty) {
      const tplLike = {
        id: this.selectedTemplateId,
        name: this.host.packMeta.name,
        desc: "",
        def: this.sceneDef,
        layerFrames: this.layerFrames
      };
      const bakedTray = bakeFallbackTrayFromScene(tplLike);
      this.lastBuild = buildPackV2Zip(
        this.host.packMeta,
        bakedTray,
        this.host.bindingProfile,
        {
          def: this.sceneDef,
          layerFrames: this.layerFrames
        }
      );
      this.dirty = false;
    }
    return this.lastBuild;
  }

  public getSceneLayerCount(): number {
    return this.sceneDef.layers.length;
  }

  public getSceneDims(): { w: number; h: number } {
    return { w: this.sceneDef.width, h: this.sceneDef.height };
  }

  private buildSimSnapshot(): SimSnapshotMap {
    const snap: SimSnapshotMap = {};
    for (const m of STANDARD_METRICS) {
      const cur = this.host.simMetrics[m.key] ?? { value: m.defaultVal, available: m.defaultAvailable };
      snap[m.key] = {
        value: cur.value,
        ratio: computeRatio(m.key, cur.value),
        unit: m.unit,
        available: cur.available
      };
    }
    return snap;
  }

  private selectedLayer(): SceneLayerDef | undefined {
    if (this.sceneDef.layers.length === 0) return undefined;
    return this.sceneDef.layers.find((l) => l.id === this.selectedLayerId) ?? this.sceneDef.layers[0];
  }

  private fillMetricDropdown(sel: HTMLSelectElement, noneLabel: string, value: string | null): void {
    sel.innerHTML = "";
    const opt0 = document.createElement("option");
    opt0.value = "";
    opt0.textContent = noneLabel;
    sel.appendChild(opt0);
    for (const m of STANDARD_METRICS) {
      const o = document.createElement("option");
      o.value = m.key;
      o.textContent = `${metricLabel(m.key)} (${m.key})`;
      sel.appendChild(o);
    }
    sel.value = value ?? "";
  }

  // ==================== MODAL CONTROLS ====================

  public openStartModal(): void {
    this.syncStartModalInputs();
    this.renderTemplates();
    el("modal-start").classList.remove("hidden");
  }

  public closeStartModal(): void {
    el("modal-start").classList.add("hidden");
  }

  public openBuiltinAssetsModal(): void {
    this.renderBuiltinAssets();
    el("modal-builtin-assets").classList.remove("hidden");
  }

  public closeBuiltinAssetsModal(): void {
    el("modal-builtin-assets").classList.add("hidden");
  }

  public openExportModal(): void {
    el<HTMLInputElement>("sc-meta-id").value = this.host.packMeta.id;
    el<HTMLInputElement>("sc-meta-name").value = this.host.packMeta.name;
    el<HTMLInputElement>("sc-meta-author").value = this.host.packMeta.author;
    this.refreshExport();
    el("modal-export").classList.remove("hidden");
  }

  public closeExportModal(): void {
    el("modal-export").classList.add("hidden");
  }

  public openSpriteSheetModal(target: SpriteSheetTarget): void {
    this.ssTarget = target;
    this.ssSourceImg = null;
    this.ssSelected = [];
    this.ssNonEmpty = [];
    this.ssPreviewFrames = [];
    this.ssLastClickedIdx = null;
    el("ss-empty-picker").classList.remove("hidden");
    el("ss-editor-body").classList.add("hidden");
    el("modal-spritesheet").classList.remove("hidden");
  }

  public closeSpriteSheetModal(): void {
    el("modal-spritesheet").classList.add("hidden");
  }

  private syncStartModalInputs(): void {
    el<HTMLInputElement>("start-w").value = String(this.sceneDef.width);
    el<HTMLInputElement>("start-h").value = String(this.sceneDef.height);
    document.querySelectorAll<HTMLButtonElement>("#start-size-presets button").forEach((btn) => {
      const w = Number(btn.dataset.w);
      const h = Number(btn.dataset.h);
      btn.classList.toggle("active", w === this.sceneDef.width && h === this.sceneDef.height);
    });
  }

  public createBlankScene(width = 64, height = 64): void {
    this.selectedTemplateId = "blank";
    this.sceneDef = createBlankSceneDef(width, height);
    this.layerFrames = new Map();
    this.flatFramesBackup.clear();
    this.selectedLayerId = "";
    this.selectedStageIdx = 0;
    this.inspectorTab = "layer";
    this.syncInspectorTabs();
    this.engine.reset();
    this.closeStartModal();
    this.renderAll();
    this.host.showToast(t("toast.blankCreated", { w: this.sceneDef.width, h: this.sceneDef.height }));
  }

  public loadTemplate(id: string): void {
    const tpl = this.templates.find((tItem) => tItem.id === id);
    if (!tpl) return;
    this.selectedTemplateId = tpl.id;
    this.sceneDef = JSON.parse(JSON.stringify(tpl.def)) as SceneDef;
    this.layerFrames = this.cloneLayerFrames(tpl.layerFrames);
    this.flatFramesBackup.clear();
    this.selectedLayerId = this.sceneDef.layers[1]?.id ?? this.sceneDef.layers[0]?.id ?? "";
    this.selectedStageIdx = 0;
    this.inspectorTab = "layer";
    this.syncInspectorTabs();
    this.engine.reset();
    this.closeStartModal();
    this.renderAll();
    this.host.showToast(t("toast.tplLoaded", { name: sceneTemplateName(tpl.id, tpl.name) }));
  }

  private uniqueLayerId(prefix = "layer"): string {
    const base = `${prefix}_${Date.now().toString(36).slice(-4)}`;
    let id = base;
    let n = 1;
    while (this.sceneDef.layers.some((l) => l.id === id)) {
      id = `${base}_${n++}`;
    }
    return id;
  }

  private nextDefaultLayerName(): string {
    let n = 1;
    while (
      this.sceneDef.layers.some((l) => l.name === `图层 ${n}` || l.name === `Layer ${n}`)
    ) {
      n++;
    }
    return t("sc.layerDefaultName", { n });
  }

  public createEmptyLayer(): void {
    const id = this.uniqueLayerId("layer");
    const maxZ = this.sceneDef.layers.reduce((m, l) => Math.max(m, l.z_index), 0);
    const name = this.nextDefaultLayerName();
    const layer: SceneLayerDef = {
      id,
      name,
      enabled: true,
      x: 0,
      y: 0,
      scale: 1,
      z_index: maxZ + 1,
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
      tint_stops: [],
      stages: [],
      opacity_metric: null,
      opacity_metric_range: [0, 100],
      opacity_output_range: [0.2, 1.0]
    };

    this.sceneDef.layers.push(layer);
    this.layerFrames.set(id, []);
    this.selectedLayerId = id;
    this.selectedStageIdx = 0;
    this.inspectorTab = "layer";
    this.syncInspectorTabs();
    this.renderAll();
    this.host.showToast(t("toast.layerCreated", { name: layer.name }));
  }

  public createTintLayer(): void {
    const id = this.uniqueLayerId("tint");
    const maxZ = this.sceneDef.layers.reduce((m, l) => Math.max(m, l.z_index), 0);
    const existingTintCount = this.sceneDef.layers.filter((l) => (l.kind ?? "sprite") === "tint").length;
    const name = t("sc.tintLayerDefaultName", { n: existingTintCount + 1 });
    const selected = this.selectedLayer();
    const fallbackSprite = this.sceneDef.layers.find((l) => (l.kind ?? "sprite") !== "tint");
    const targetId =
      selected && (selected.kind ?? "sprite") !== "tint"
        ? selected.id
        : fallbackSprite?.id ?? "__all__";
    const layer = makeTintLayerDef({
      id,
      name,
      target_layer_id: targetId,
      z_index: selected ? selected.z_index : maxZ + 1,
      metric: "temp.cpu",
      tint_palette: "custom",
      tint_stops: [
        { value: 40, color: "#36e0d6", strength: 0 },
        { value: 65, color: "#ffe448", strength: 0.55 },
        { value: 85, color: "#ff2a38", strength: 0.85 }
      ]
    });
    this.ensureMetricAvailable(layer.metric);
    this.sceneDef.layers.push(layer);
    this.layerFrames.set(id, []);
    this.selectedLayerId = id;
    this.selectedStageIdx = 0;
    this.inspectorTab = "layer";
    this.syncInspectorTabs();
    this.renderAll();
    this.host.showToast(t("toast.layerCreated", { name: layer.name }));
  }

  private maybeCenterLayerOnFirstFrame(layer: SceneLayerDef, firstRgba: RgbaBuffer, hadZeroFrames: boolean): void {
    if (hadZeroFrames && layer.x === 0 && layer.y === 0) {
      layer.x = Math.max(0, Math.floor((this.sceneDef.width - firstRgba.width) / 2));
      layer.y = Math.max(0, Math.floor((this.sceneDef.height - firstRgba.height) / 2));
      el<HTMLInputElement>("sc-l-x").value = String(layer.x);
      el<HTMLInputElement>("sc-l-y").value = String(layer.y);
      this.updateTransformSummary(layer);
    }
  }

  private async decodeUploadFilesToFrames(
    files: File[],
    defaultMs = 280
  ): Promise<{ rgba: RgbaBuffer; ms: number }[]> {
    if (files.length === 0) return [];
    const out: { rgba: RgbaBuffer; ms: number }[] = [];
    for (const f of files) {
      const lower = f.name.toLowerCase();
      if (lower.endsWith(".gif")) {
        const bytes = new Uint8Array(await f.arrayBuffer());
        out.push(...subsampleSceneFrames(decodeGif(bytes), 12));
        continue;
      }
      if (lower.endsWith(".png")) {
        try {
          const bytes = new Uint8Array(await f.arrayBuffer());
          const apng = await this.host.decodeApngFrames(bytes);
          if (apng.length > 1) {
            out.push(...subsampleSceneFrames(apng, 12));
            continue;
          }
        } catch {
          // Regular static transparent PNG falls through cleanly
        }
      }
      const rgba = await this.host.decodeFileToRgba(f);
      out.push({ rgba, ms: defaultMs });
    }
    return out;
  }

  private appendFramesToFlatLayer(
    layer: SceneLayerDef,
    newFrames: { rgba: RgbaBuffer; ms: number }[],
    toastAction = t("toast.actionImport")
  ): void {
    if (newFrames.length === 0) return;
    const fitted = newFrames.map((f) => ({
      rgba: fitFrameToBox(f.rgba, this.sceneDef.width, this.sceneDef.height),
      ms: f.ms
    }));
    const existing = this.layerFrames.get(layer.id) ?? [];
    const hadZero = existing.length === 0;
    existing.push(...fitted);
    this.layerFrames.set(layer.id, existing);
    layer.frames = existing.map((f, idx) => ({
      file: `frame_${String(idx + 1).padStart(2, "0")}.png`,
      ms: f.ms
    }));
    this.maybeCenterLayerOnFirstFrame(layer, fitted[0].rgba, hadZero);
    this.renderLayerInspector();
    this.renderLayersList();
    this.markDirty();
    this.host.showToast(t("toast.layerAppended", { name: layer.name, action: toastAction, count: fitted.length }));
  }

  public addLayerFromFrames(rawName: string, frames: { rgba: RgbaBuffer; ms: number }[]): void {
    if (frames.length === 0) return;
    const name = rawName;

    const id = this.uniqueLayerId("layer");
    const maxZ = this.sceneDef.layers.reduce((m, l) => Math.max(m, l.z_index), 0);
    const fittedFrames = frames.map((f) => {
      const fitted = fitFrameToBox(f.rgba, this.sceneDef.width, this.sceneDef.height);
      return {
        ms: f.ms,
        rgba: { width: fitted.width, height: fitted.height, data: new Uint8ClampedArray(fitted.data) }
      };
    });

    const layer: SceneLayerDef = {
      id,
      name,
      enabled: true,
      x: Math.max(0, Math.floor((this.sceneDef.width - fittedFrames[0].rgba.width) / 2)),
      y: Math.max(0, Math.floor((this.sceneDef.height - fittedFrames[0].rgba.height) / 2)),
      scale: 1,
      z_index: maxZ + 1,
      opacity: 1,
      frames: fittedFrames.map((f, i) => ({ file: `frame_${String(i + 1).padStart(2, "0")}.png`, ms: f.ms })),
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
      tint_stops: [],
      stages: [],
      opacity_metric: null,
      opacity_metric_range: [0, 100],
      opacity_output_range: [0.2, 1.0]
    };

    this.sceneDef.layers.push(layer);
    this.layerFrames.set(id, fittedFrames);
    this.selectedLayerId = id;
    this.selectedStageIdx = 0;
    this.inspectorTab = "layer";
    this.syncInspectorTabs();
    this.closeBuiltinAssetsModal();
    this.renderAll();
    this.host.showToast(t("toast.builtinImported", { name, count: fittedFrames.length }));
  }

  public duplicateLayer(layerId: string): void {
    const src = this.sceneDef.layers.find((l) => l.id === layerId);
    if (!src) return;
    const srcFrames = this.layerFrames.get(layerId) ?? [];
    const copy = JSON.parse(JSON.stringify(src)) as SceneLayerDef;
    copy.id = this.uniqueLayerId("copy");
    copy.name = `${src.name}${t("sc.layerCopySuffix")}`;
    copy.x = Math.min(Math.max(0, src.x + 4), Math.max(0, this.sceneDef.width - 8));
    copy.y = Math.min(Math.max(0, src.y + 4), Math.max(0, this.sceneDef.height - 8));
    copy.z_index = this.sceneDef.layers.reduce((m, l) => Math.max(m, l.z_index), 0) + 1;

    this.sceneDef.layers.push(copy);
    this.layerFrames.set(copy.id, this.cloneFrameList(srcFrames));
    this.selectedLayerId = copy.id;
    this.selectedStageIdx = 0;
    this.renderAll();
    this.host.showToast(t("toast.layerDuplicated", { name: copy.name }));
  }

  // ==================== SPRITESHEET MODAL LOGIC ====================

  private ssStepMs(): number {
    const fps = Math.min(15, Math.max(0.5, this.ssFps));
    return Math.max(80, Math.round(1000 / fps));
  }

  private async loadSpriteSheetFile(file: File): Promise<void> {
    const img = await this.host.decodeFileToRgba(file);
    this.ssSourceImg = img;

    if (img.width > img.height && img.width % img.height === 0 && img.width / img.height <= 16) {
      this.ssCols = img.width / img.height;
      this.ssRows = 1;
    } else if (img.height > img.width && img.height % img.width === 0 && img.height / img.width <= 16) {
      this.ssCols = 1;
      this.ssRows = img.height / img.width;
    } else {
      this.ssCols = Math.min(8, Math.max(1, Math.round(img.width / Math.max(16, Math.min(img.width, img.height)))));
      this.ssRows = 1;
    }

    el<HTMLInputElement>("ss-cols").value = String(this.ssCols);
    el<HTMLInputElement>("ss-rows").value = String(this.ssRows);
    el<HTMLInputElement>("ss-fps").value = String(this.ssFps);
    el<HTMLInputElement>("ss-crop-union").checked = this.ssCropUnion;
    el("ss-file-info").textContent = `${file.name} · ${img.width}×${img.height}`;

    el("ss-empty-picker").classList.add("hidden");
    el("ss-editor-body").classList.remove("hidden");

    this.recomputeSpriteSheetGrid(true);
  }

  private recomputeSpriteSheetGrid(selectNonEmpty = false): void {
    if (!this.ssSourceImg) return;
    const inspected = inspectSpriteSheetCells(this.ssSourceImg, this.ssCols, this.ssRows);
    this.ssCellW = inspected.cellW;
    this.ssCellH = inspected.cellH;
    this.ssNonEmpty = inspected.nonEmpty;

    if (selectNonEmpty) {
      this.ssSelected = inspected.nonEmpty
        .map((ok, idx) => (ok ? idx : -1))
        .filter((idx) => idx >= 0);
    } else {
      this.ssSelected = this.ssSelected.filter((idx) => idx >= 0 && idx < inspected.nonEmpty.length);
    }

    this.renderSpriteSheetRowButtons();
    this.renderSpriteSheetGrid();
    this.rebuildSpriteSheetPreview();
  }

  private renderSpriteSheetRowButtons(): void {
    const wrap = el("ss-row-btns");
    wrap.innerHTML = "";
    if (this.ssRows <= 1) return;
    for (let r = 0; r < this.ssRows; r++) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "btn btn-xs";
      btn.textContent = t("modal.ssSelRow", { row: r + 1 });
      btn.onclick = () => {
        const picked: number[] = [];
        for (let c = 0; c < this.ssCols; c++) {
          const idx = r * this.ssCols + c;
          if (this.ssNonEmpty[idx]) picked.push(idx);
        }
        this.ssSelected = picked;
        this.renderSpriteSheetGrid();
        this.rebuildSpriteSheetPreview();
      };
      wrap.appendChild(btn);
    }
  }

  private renderSpriteSheetGrid(): void {
    const src = this.ssSourceImg;
    if (!src) return;

    const scale = Math.max(
      1,
      Math.min(4, Math.floor(480 / Math.max(1, src.width)), Math.floor(260 / Math.max(1, src.height)))
    );
    this.ssGridScale = scale;

    const cvs = el<HTMLCanvasElement>("ss-grid-canvas");
    const cw = src.width * scale;
    const ch = src.height * scale;
    if (cvs.width !== cw || cvs.height !== ch) {
      cvs.width = cw;
      cvs.height = ch;
    }

    const ctx = cvs.getContext("2d");
    if (!ctx) return;

    const off = document.createElement("canvas");
    off.width = src.width;
    off.height = src.height;
    const offCtx = off.getContext("2d");
    if (offCtx) {
      offCtx.putImageData(new ImageData(new Uint8ClampedArray(src.data), src.width, src.height), 0, 0);
      ctx.imageSmoothingEnabled = false;
      ctx.clearRect(0, 0, cw, ch);
      ctx.drawImage(off, 0, 0, cw, ch);
    }

    const orderMap = new Map<number, number>();
    this.ssSelected.forEach((cellIdx, pos) => orderMap.set(cellIdx, pos + 1));

    const cellDrawW = this.ssCellW * scale;
    const cellDrawH = this.ssCellH * scale;
    ctx.font = "bold 11px sans-serif";
    ctx.textBaseline = "top";

    for (let r = 0; r < this.ssRows; r++) {
      for (let c = 0; c < this.ssCols; c++) {
        const idx = r * this.ssCols + c;
        const rx = c * cellDrawW;
        const ry = r * cellDrawH;

        if (!this.ssNonEmpty[idx]) {
          ctx.fillStyle = "rgba(8, 12, 20, 0.56)";
          ctx.fillRect(rx, ry, cellDrawW, cellDrawH);
        }

        const order = orderMap.get(idx);
        if (order !== undefined) {
          ctx.fillStyle = "rgba(54, 215, 207, 0.16)";
          ctx.fillRect(rx, ry, cellDrawW, cellDrawH);
          ctx.strokeStyle = "#36d7cf";
          ctx.lineWidth = 2;
          ctx.strokeRect(rx + 1, ry + 1, Math.max(1, cellDrawW - 2), Math.max(1, cellDrawH - 2));

          const badgeText = String(order);
          const tw = Math.max(14, ctx.measureText(badgeText).width + 6);
          ctx.fillStyle = "#0e2228";
          ctx.fillRect(rx + 2, ry + 2, tw, 15);
          ctx.fillStyle = "#36d7cf";
          ctx.fillText(badgeText, rx + 5, ry + 3);
        } else {
          ctx.strokeStyle = "rgba(255, 255, 255, 0.25)";
          ctx.lineWidth = 1;
          ctx.strokeRect(rx + 0.5, ry + 0.5, cellDrawW, cellDrawH);
        }
      }
    }
  }

  private rebuildSpriteSheetPreview(): void {
    const confirmBtn = el<HTMLButtonElement>("btn-ss-confirm");
    if (!this.ssSourceImg || this.ssSelected.length === 0) {
      this.ssPreviewFrames = [];
      confirmBtn.disabled = true;
      el("ss-sel-stats").textContent = t("modal.ssSelEmpty");
      const pCanvas = el<HTMLCanvasElement>("ss-anim-preview");
      pCanvas.getContext("2d")?.clearRect(0, 0, pCanvas.width, pCanvas.height);
      return;
    }

    const sliced = sliceSpriteSheetCells(
      this.ssSourceImg,
      this.ssCols,
      this.ssRows,
      this.ssSelected,
      this.ssStepMs(),
      this.ssCropUnion
    );
    this.ssPreviewFrames = sliced.map((f) => fitFrameToBox(f.image, 48, 48));
    this.ssPreviewIdx = 0;
    this.ssPreviewAccMs = 0;
    confirmBtn.disabled = false;
    el("ss-sel-stats").textContent = t("modal.ssSelStats", {
      count: sliced.length,
      cw: this.ssCellW,
      ch: this.ssCellH,
      fps: this.ssFps
    });
    this.drawSpriteSheetPreviewFrame();
  }

  private drawSpriteSheetPreviewFrame(): void {
    const cvs = el<HTMLCanvasElement>("ss-anim-preview");
    const ctx = cvs.getContext("2d");
    if (!ctx || this.ssPreviewFrames.length === 0) return;
    const frame = this.ssPreviewFrames[this.ssPreviewIdx % this.ssPreviewFrames.length];
    const off = document.createElement("canvas");
    off.width = frame.width;
    off.height = frame.height;
    const offCtx = off.getContext("2d");
    if (!offCtx) return;
    offCtx.putImageData(new ImageData(new Uint8ClampedArray(frame.data), frame.width, frame.height), 0, 0);

    const scale = Math.min(cvs.width / Math.max(1, frame.width), cvs.height / Math.max(1, frame.height));
    const dw = Math.max(1, Math.round(frame.width * scale));
    const dh = Math.max(1, Math.round(frame.height * scale));
    const dx = Math.floor((cvs.width - dw) / 2);
    const dy = Math.floor((cvs.height - dh) / 2);

    ctx.imageSmoothingEnabled = false;
    ctx.clearRect(0, 0, cvs.width, cvs.height);
    ctx.drawImage(off, dx, dy, dw, dh);
  }

  private confirmSpriteSheetImport(): void {
    if (!this.ssSourceImg || this.ssSelected.length === 0) return;
    const sliced = sliceSpriteSheetCells(
      this.ssSourceImg,
      this.ssCols,
      this.ssRows,
      this.ssSelected,
      this.ssStepMs(),
      this.ssCropUnion
    );
    if (sliced.length === 0) return;

    const target = this.ssTarget;
    const sel = this.selectedLayer();
    if (!sel) {
      this.closeSpriteSheetModal();
      return;
    }

    if (target.kind === "append_layer") {
      this.closeSpriteSheetModal();
      this.appendFramesToFlatLayer(
        sel,
        sliced.map((f) => ({ rgba: f.image, ms: f.ms })),
        t("toast.actionSheet")
      );
      return;
    }

    const newFrames = sliced.map((f) => ({
      rgba: fitFrameToBox(f.image, this.sceneDef.width, this.sceneDef.height),
      ms: f.ms
    }));
    this.closeSpriteSheetModal();
    if (sel.stages[target.stageIdx]) {
      sel.stages[target.stageIdx].fps = this.ssFps;
    }
    this.appendFramesToStage(sel, target.stageIdx, newFrames);
    this.host.showToast(t("toast.stageImported", { count: newFrames.length, name: sel.stages[target.stageIdx]?.name ?? "" }));
  }

  // ==================== ACCORDION STAGE_ANIM HELPERS ====================

  private getStageSlices(layer: SceneLayerDef): { rgba: RgbaBuffer; ms: number }[][] {
    const allFrames = this.layerFrames.get(layer.id) ?? [];
    return layer.stages.map((st) => {
      if (st.frame_count <= 0) return [];
      return allFrames.slice(st.frame_start, st.frame_start + st.frame_count);
    });
  }

  private commitStageSlices(layer: SceneLayerDef, slices: { rgba: RgbaBuffer; ms: number }[][]): void {
    const flat: { rgba: RgbaBuffer; ms: number }[] = [];
    layer.stages.forEach((st, idx) => {
      const s = slices[idx] ?? [];
      st.frame_start = flat.length;
      st.frame_count = s.length;
      for (const f of s) flat.push(f);
    });
    this.layerFrames.set(layer.id, flat);
    layer.frames = flat.map((f, idx) => ({
      file: `frame_${String(idx + 1).padStart(2, "0")}.png`,
      ms: f.ms
    }));
  }

  private enterStageAnimMode(layer: SceneLayerDef): void {
    if (layer.stages.length > 0) return;
    const existing = this.layerFrames.get(layer.id) ?? [];
    if (existing.length > 0) {
      this.flatFramesBackup.set(layer.id, this.cloneFrameList(existing));
    }
    this.layerFrames.set(layer.id, []);
    layer.frames = [];
    layer.stages = [
      {
        name: t("sc.stageDefaultName", { n: 1 }),
        min_value: layer.visible_gte ?? 50,
        frame_start: 0,
        frame_count: 0,
        fps: 5
      }
    ];
    if (!layer.metric) layer.metric = "mem.usage";
    layer.visible_gte = null;
    layer.visible_lte = null;
    layer.only_when_composite = false;
    this.selectedStageIdx = 0;
  }

  private leaveStageAnimMode(layer: SceneLayerDef): void {
    layer.stages = [];
    const current = this.layerFrames.get(layer.id) ?? [];
    if (current.length === 0) {
      const backup = this.flatFramesBackup.get(layer.id);
      if (backup && backup.length > 0) {
        const restored = this.cloneFrameList(backup);
        this.layerFrames.set(layer.id, restored);
        layer.frames = restored.map((f, idx) => ({
          file: `frame_${String(idx + 1).padStart(2, "0")}.png`,
          ms: f.ms
        }));
      }
    }
    this.flatFramesBackup.delete(layer.id);
  }

  private ensureMetricAvailable(metricKey: string | null): void {
    if (!metricKey) return;
    const entry = this.host.simMetrics[metricKey];
    if (!entry) return;
    if (!entry.available) {
      entry.available = true;
      this.syncMetricSliderDisplays(metricKey);
    }
  }

  private previewStageOnCanvas(layer: SceneLayerDef, stageIdx: number, forceUnpause = false): void {
    if (!layer.metric) return;
    const st = layer.stages[stageIdx];
    const entry = this.host.simMetrics[layer.metric];
    if (!st || !entry) return;

    entry.available = true;
    const curActive = this.activeStageIndexForLayer(layer, this.buildSimSnapshot());
    if (curActive !== stageIdx) {
      entry.value = Math.max(0, st.min_value);
    }
    if (forceUnpause && !this.playing) {
      this.playing = true;
      el("btn-sc-play").textContent = t("sc.pause");
    }
    this.syncMetricSliderDisplays(layer.metric);
    this.renderStage(0);
  }

  private getPreviewFrameForLayer(layer: SceneLayerDef, snap: SimSnapshotMap): RgbaBuffer | undefined {
    const frames = this.layerFrames.get(layer.id);
    if (!frames || frames.length === 0) return undefined;
    if (layer.playback === "stage_anim" && layer.stages.length > 0) {
      const idx = this.activeStageIndexForLayer(layer, snap);
      if (idx === null) return undefined;
      const st = layer.stages[idx];
      if (!st || st.frame_count <= 0 || st.frame_start >= frames.length) return undefined;
      return frames[st.frame_start]?.rgba;
    }
    return frames[0]?.rgba;
  }

  private activeStageIndexForLayer(layer: SceneLayerDef, snap: SimSnapshotMap): number | null {
    if (layer.playback !== "stage_anim" || layer.stages.length === 0) return null;
    let reading = layer.metric ? snap[layer.metric] : undefined;
    if ((!reading || !reading.available) && layer.fallback) {
      reading = snap[layer.fallback];
    }
    if (!reading || !reading.available) return null;
    let bestIdx: number | null = null;
    let bestMin = -Infinity;
    layer.stages.forEach((st, idx) => {
      if (reading!.value >= st.min_value && st.min_value >= bestMin) {
        bestMin = st.min_value;
        bestIdx = idx;
      }
    });
    return bestIdx;
  }

  private refreshStageActiveDots(): void {
    const sel = this.selectedLayer();
    if (!sel || sel.playback !== "stage_anim") return;
    const snap = this.buildSimSnapshot();
    const playingIdx = this.activeStageIndexForLayer(sel, snap);
    document.querySelectorAll<HTMLElement>("#sc-stages-summary-list [data-stage-dot]").forEach((dot) => {
      const idx = Number(dot.dataset.stageDot);
      dot.classList.toggle("playing", idx === playingIdx);
    });
    document.querySelectorAll<HTMLElement>("#sc-stages-summary-list [data-stage-preview]").forEach((btn) => {
      const idx = Number(btn.dataset.stagePreview);
      btn.classList.toggle("active", idx === playingIdx);
    });

    const statusEl = el("sc-stage-preview-status");
    const meta = STANDARD_METRICS.find((m) => m.key === sel.metric);
    const reading = sel.metric ? snap[sel.metric] : undefined;
    const unit = meta?.unit ?? "";
    const mLabel = sel.metric ? metricLabel(sel.metric) : t("sc.compPickMetric");

    statusEl.classList.remove("is-active", "is-hidden");
    if (!reading || !reading.available) {
      statusEl.classList.add("is-hidden");
      statusEl.textContent = t("sc.stagePreviewHintNoSensor", { metric: mLabel });
    } else if (playingIdx === null || !sel.stages[playingIdx]) {
      const lowestMin = sel.stages.length > 0 ? Math.min(...sel.stages.map((s) => s.min_value)) : 0;
      statusEl.classList.add("is-hidden");
      statusEl.textContent = t("sc.stagePreviewHintBelow", {
        metric: mLabel,
        val: reading.value,
        unit,
        min: lowestMin
      });
    } else if (sel.stages[playingIdx].frame_count <= 0) {
      const st = sel.stages[playingIdx];
      statusEl.classList.add("is-hidden");
      statusEl.textContent = t("sc.stagePreviewHintEmpty", {
        name: st.name,
        metric: mLabel,
        val: reading.value,
        unit
      });
    } else {
      const st = sel.stages[playingIdx];
      statusEl.classList.add("is-active");
      statusEl.textContent = t("sc.stagePreviewing", {
        name: st.name,
        fps: st.fps ?? 5,
        metric: mLabel,
        val: reading.value,
        unit
      });
    }
  }

  private appendFramesToStage(
    layer: SceneLayerDef,
    stageIdx: number,
    newFrames: { rgba: RgbaBuffer; ms: number }[]
  ): void {
    const st = layer.stages[stageIdx];
    if (!st || newFrames.length === 0) return;
    const hadZero = (this.layerFrames.get(layer.id)?.length ?? 0) === 0;
    const slices = this.getStageSlices(layer);
    const fitted = newFrames.map((f) => ({
      rgba: fitFrameToBox(f.rgba, this.sceneDef.width, this.sceneDef.height),
      ms: f.ms
    }));
    slices[stageIdx] = [...(slices[stageIdx] ?? []), ...fitted];
    this.commitStageSlices(layer, slices);
    this.maybeCenterLayerOnFirstFrame(layer, fitted[0].rgba, hadZero);
    this.selectedStageIdx = stageIdx;
    this.renderStagesAccordion(layer);
    this.renderLayersList();
    this.previewStageOnCanvas(layer, stageIdx, true);
    this.markDirty();
  }

  private stageSummaryText(st: LayerStageDef): string {
    const fps = st.fps ?? 5;
    const countLabel =
      st.frame_count > 0 ? t("sc.stageFramesCount", { count: st.frame_count }) : t("sc.stageNeedFrames");
    return t("sc.stageSummary", { name: st.name, min: st.min_value, fps, countLabel });
  }

  private renderStagesAccordion(layer: SceneLayerDef): void {
    const listWrap = el("sc-stages-summary-list");
    const detailCard = el("sc-stage-detail-card");
    listWrap.innerHTML = "";
    detailCard.innerHTML = "";

    const slices = this.getStageSlices(layer);
    const playingIdx = this.activeStageIndexForLayer(layer, this.buildSimSnapshot());

    if (this.selectedStageIdx !== null && this.selectedStageIdx >= layer.stages.length) {
      this.selectedStageIdx = layer.stages.length > 0 ? layer.stages.length - 1 : null;
    }

    layer.stages.forEach((stage, sIdx) => {
      const isExpanded = this.selectedStageIdx === sIdx;
      const row = document.createElement("div");
      row.className = "sc-stage-summary-row" + (isExpanded ? " active" : "");
      row.onclick = () => {
        const willExpand = !isExpanded;
        this.selectedStageIdx = willExpand ? sIdx : null;
        this.renderStagesAccordion(layer);
        if (willExpand) {
          this.previewStageOnCanvas(layer, sIdx, false);
        }
      };

      const left = document.createElement("div");
      left.className = "sc-stage-summary-left";
      const dot = document.createElement("span");
      dot.className = "sc-stage-dot" + (playingIdx === sIdx ? " playing" : "");
      dot.dataset.stageDot = String(sIdx);

      const text = document.createElement("span");
      text.className = "sc-stage-summary-text";
      text.dataset.stageSummary = String(sIdx);
      text.textContent = this.stageSummaryText(stage);
      left.append(dot, text);

      const acts = document.createElement("div");
      acts.className = "sc-stage-actions";

      const prevBtn = document.createElement("button");
      prevBtn.type = "button";
      prevBtn.className = "btn btn-xs" + (playingIdx === sIdx ? " active" : "");
      prevBtn.dataset.stagePreview = String(sIdx);
      prevBtn.textContent = "▶";
      prevBtn.title = t("sc.stagePreviewTitle");
      prevBtn.onclick = (e) => {
        e.stopPropagation();
        this.selectedStageIdx = sIdx;
        this.renderStagesAccordion(layer);
        this.previewStageOnCanvas(layer, sIdx, true);
      };

      const dupBtn = document.createElement("button");
      dupBtn.type = "button";
      dupBtn.className = "btn btn-xs";
      dupBtn.textContent = t("sc.stageDupShort");
      dupBtn.title = t("sc.stageDupTitle");
      dupBtn.onclick = (e) => {
        e.stopPropagation();
        const nextSlices = this.getStageSlices(layer);
        const copiedFrames = this.cloneFrameList(nextSlices[sIdx] ?? []);
        const maxVal = STANDARD_METRICS.find((m) => m.key === layer.metric)?.max ?? 100;
        const inc = maxVal > 500 ? 500 : 20;
        const newStage: LayerStageDef = {
          name: `${stage.name}${t("sc.layerCopySuffix")}`,
          min_value: Math.min(maxVal, Math.round(stage.min_value + inc)),
          frame_start: 0,
          frame_count: copiedFrames.length,
          fps: stage.fps ?? 5
        };
        layer.stages.push(newStage);
        nextSlices.push(copiedFrames);
        this.commitStageSlices(layer, nextSlices);
        this.selectedStageIdx = layer.stages.length - 1;
        this.renderStagesAccordion(layer);
        this.renderLayersList();
        this.markDirty();
      };

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "btn btn-xs btn-danger";
      delBtn.textContent = "×";
      delBtn.title = t("sc.stageDelTitle");
      delBtn.disabled = layer.stages.length <= 1;
      delBtn.onclick = (e) => {
        e.stopPropagation();
        if (layer.stages.length <= 1) return;
        const nextSlices = this.getStageSlices(layer);
        nextSlices.splice(sIdx, 1);
        layer.stages.splice(sIdx, 1);
        this.commitStageSlices(layer, nextSlices);
        if (this.selectedStageIdx === sIdx) {
          this.selectedStageIdx = Math.min(sIdx, layer.stages.length - 1);
        } else if (this.selectedStageIdx !== null && this.selectedStageIdx > sIdx) {
          this.selectedStageIdx -= 1;
        }
        this.renderStagesAccordion(layer);
        this.renderLayersList();
        this.markDirty();
      };

      acts.append(prevBtn, dupBtn, delBtn);
      row.append(left, acts);
      listWrap.appendChild(row);
    });

    if (this.selectedStageIdx === null || !layer.stages[this.selectedStageIdx]) {
      detailCard.classList.add("hidden");
      detailCard.ondragover = null;
      detailCard.ondragleave = null;
      detailCard.ondrop = null;
      this.refreshStageActiveDots();
      return;
    }

    detailCard.classList.remove("hidden");
    const sIdx = this.selectedStageIdx;
    const stage = layer.stages[sIdx];
    const stageFrames = slices[sIdx] ?? [];

    detailCard.ondragover = (e) => {
      e.preventDefault();
      detailCard.classList.add("dragover");
    };
    detailCard.ondragleave = () => detailCard.classList.remove("dragover");
    detailCard.ondrop = (e) => {
      e.preventDefault();
      detailCard.classList.remove("dragover");
      const files = Array.from(e.dataTransfer?.files ?? []);
      if (files.length === 0) return;
      void (async () => {
        const ms = Math.max(80, Math.round(1000 / Math.max(0.5, stage.fps ?? 5)));
        const decoded = await this.decodeUploadFilesToFrames(files, ms);
        this.appendFramesToStage(layer, sIdx, decoded);
      })();
    };

    const updateSummaryLine = () => {
      const target = listWrap.querySelector<HTMLElement>(`[data-stage-summary="${sIdx}"]`);
      if (target) target.textContent = this.stageSummaryText(stage);
    };

    const grid = document.createElement("div");
    grid.className = "sc-stage-detail-grid";

    const nameLbl = document.createElement("label");
    const nameCap = document.createElement("span");
    nameCap.textContent = t("sc.stageName");
    const nameInp = document.createElement("input");
    nameInp.type = "text";
    nameInp.value = stage.name;
    nameInp.oninput = () => {
      stage.name = nameInp.value;
      updateSummaryLine();
      this.markDirty();
    };
    nameLbl.append(nameCap, nameInp);

    const minLbl = document.createElement("label");
    const minCap = document.createElement("span");
    minCap.textContent = t("sc.stageMinVal");
    const minInp = document.createElement("input");
    minInp.type = "number";
    minInp.step = "1";
    minInp.value = String(stage.min_value);
    minInp.oninput = () => {
      stage.min_value = parseFloat(minInp.value) || 0;
      updateSummaryLine();
      this.markDirty();
    };
    minLbl.append(minCap, minInp);

    const fpsLbl = document.createElement("label");
    const fpsCap = document.createElement("span");
    fpsCap.textContent = t("sc.stageFps");
    const fpsInp = document.createElement("input");
    fpsInp.type = "number";
    fpsInp.min = "0.5";
    fpsInp.max = "15";
    fpsInp.step = "0.5";
    fpsInp.value = String(stage.fps ?? 5);
    fpsInp.oninput = () => {
      stage.fps = Math.min(15, Math.max(0.5, parseFloat(fpsInp.value) || 5));
      updateSummaryLine();
      if (stage.frame_count > 0) {
        this.previewStageOnCanvas(layer, sIdx, false);
      }
      this.markDirty();
    };
    fpsLbl.append(fpsCap, fpsInp);

    grid.append(nameLbl, minLbl, fpsLbl);
    detailCard.appendChild(grid);

    const headRow = document.createElement("div");
    headRow.className = "subcard-title-row";
    const fTitle = document.createElement("span");
    fTitle.textContent = t("sc.stageFramesTitle", { count: stageFrames.length });
    const btnGroup = document.createElement("div");
    btnGroup.className = "btn-group";

    const addImgsBtn = document.createElement("button");
    addImgsBtn.type = "button";
    addImgsBtn.className = "btn btn-xs btn-primary";
    addImgsBtn.textContent = t("sc.addFrame");
    addImgsBtn.onclick = () => {
      this.activeStageUploadIdx = sIdx;
      el<HTMLInputElement>("sc-stage-add-input").click();
    };

    const addSheetBtn = document.createElement("button");
    addSheetBtn.type = "button";
    addSheetBtn.className = "btn btn-xs";
    addSheetBtn.textContent = t("sc.addSheet");
    addSheetBtn.onclick = () => this.openSpriteSheetModal({ kind: "append_stage", stageIdx: sIdx });

    btnGroup.append(addImgsBtn, addSheetBtn);
    headRow.append(fTitle, btnGroup);
    detailCard.appendChild(headRow);

    if (stageFrames.length === 0) {
      const emptyHint = document.createElement("div");
      emptyHint.className = "hint";
      emptyHint.textContent = t("sc.stageEmptyHint");
      detailCard.appendChild(emptyHint);
    } else {
      const strip = document.createElement("div");
      strip.className = "sc-frames-strip";
      stageFrames.forEach((f, fIdx) => {
        const chip = document.createElement("div");
        chip.className = "sc-frame-chip";
        const cvs = document.createElement("canvas");
        drawRgbaBuf(cvs, f.rgba);

        const rmBtn = document.createElement("button");
        rmBtn.type = "button";
        rmBtn.className = "btn btn-xs btn-danger";
        rmBtn.textContent = t("sc.delShort");
        rmBtn.onclick = () => {
          const nextSlices = this.getStageSlices(layer);
          nextSlices[sIdx].splice(fIdx, 1);
          this.commitStageSlices(layer, nextSlices);
          this.renderStagesAccordion(layer);
          this.renderLayersList();
          this.markDirty();
        };

        chip.append(cvs, rmBtn);
        strip.appendChild(chip);
      });
      detailCard.appendChild(strip);
    }

    this.refreshStageActiveDots();
  }

  // ==================== FULL WORKSPACE RENDER ====================

  public onLanguageChanged(): void {
    el("btn-sc-play").textContent = this.playing ? t("sc.pause") : t("sc.play");
    el("btn-sc-all-metrics").textContent = this.allMetricsOpen
      ? t("sc.allMetricsOpen")
      : t("sc.allMetricsClosed");
    this.renderAll();
    if (!el("modal-start").classList.contains("hidden")) {
      this.renderTemplates();
    }
    if (!el("modal-builtin-assets").classList.contains("hidden")) {
      this.renderBuiltinAssets();
    }
    if (!el("modal-spritesheet").classList.contains("hidden") && this.ssSourceImg) {
      this.renderSpriteSheetRowButtons();
      this.rebuildSpriteSheetPreview();
    }
  }

  public renderAll(): void {
    this.syncCanvasControls();
    this.renderLayersList();
    this.renderLayerInspector();
    this.renderCompositeRules();
    this.renderSimulator();
    this.renderStage(0);
    this.refreshExport();
    this.host.onSyncHeader();
  }

  private syncCanvasControls(): void {
    el<HTMLInputElement>("sc-width").value = String(this.sceneDef.width);
    el<HTMLInputElement>("sc-height").value = String(this.sceneDef.height);
    el<HTMLSelectElement>("sc-zoom").value = this.zoomMode;
    el("sc-empty-overlay").classList.toggle("hidden", this.sceneDef.layers.length > 0);

    document.querySelectorAll<HTMLButtonElement>("#sc-size-presets button").forEach((btn) => {
      const w = Number(btn.dataset.w);
      const h = Number(btn.dataset.h);
      btn.classList.toggle("active", w === this.sceneDef.width && h === this.sceneDef.height);
    });
  }

  private renderTemplates(): void {
    const wrap = el("sc-templates-list");
    wrap.innerHTML = "";
    const previewSnap: SimSnapshotMap = {};
    for (const m of STANDARD_METRICS) {
      previewSnap[m.key] = {
        value: m.defaultVal,
        ratio: computeRatio(m.key, m.defaultVal),
        unit: m.unit,
        available: true
      };
    }

    for (const tpl of this.templates) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "template-card start-tpl-card" + (tpl.id === this.selectedTemplateId ? " active" : "");

      const thumb = document.createElement("canvas");
      thumb.className = "start-tpl-thumb";
      this.tplPreviewEngine.reset();
      const rendered = this.tplPreviewEngine.render(tpl.def, tpl.layerFrames, previewSnap, 0);
      drawRgbaBuf(thumb, rendered.canvas);

      const text = document.createElement("div");
      text.className = "start-tpl-text";
      const title = document.createElement("div");
      title.className = "tpl-title";
      title.textContent = sceneTemplateName(tpl.id, tpl.name);
      const sub = document.createElement("div");
      sub.className = "tpl-sub";
      sub.textContent = sceneTemplateDesc(tpl.id, tpl.desc);
      text.append(title, sub);

      btn.append(thumb, text);
      btn.onclick = () => this.loadTemplate(tpl.id);
      wrap.appendChild(btn);
    }
  }

  private renderLayersList(): void {
    el("sc-layer-count").textContent = String(this.sceneDef.layers.length);
    const wrap = el("sc-layers-list");
    wrap.innerHTML = "";

    const hasLayers = this.sceneDef.layers.length > 0;
    el("sc-empty-overlay").classList.toggle("hidden", hasLayers);
    el("sc-no-layer-hint").classList.toggle("hidden", hasLayers);
    el("sc-layer-editor-wrap").classList.toggle("hidden", !hasLayers);

    if (!hasLayers) return;

    const sorted = [...this.sceneDef.layers].sort((a, b) => b.z_index - a.z_index);
    const activeId = this.selectedLayer()?.id ?? "";

    for (const layer of sorted) {
      const row = document.createElement("div");
      row.className = "sc-layer-item" + (layer.id === activeId ? " active" : "");
      row.onclick = () => {
        this.selectedLayerId = layer.id;
        this.selectedStageIdx = 0;
        this.inspectorTab = "layer";
        this.syncInspectorTabs();
        this.renderLayersList();
        this.renderLayerInspector();
        this.renderStage(0);
      };

      const left = document.createElement("div");
      left.className = "sc-layer-left";
      let thumbEl: HTMLElement;
      if ((layer.kind ?? "sprite") === "tint") {
        const swatch = document.createElement("div");
        swatch.className = "sc-tint-swatch";
        const stops =
          layer.tint_palette === "custom"
            ? [...(layer.tint_stops ?? [])].sort((a, b) => a.value - b.value)
            : this.getPresetStopsForRange(layer.tint_palette, layer.tint_range);
        if (stops.length >= 2) {
          swatch.style.background = `linear-gradient(135deg, ${stops[0].color}, ${stops[stops.length - 1].color})`;
        } else if (stops.length === 1) {
          swatch.style.background = stops[0].color;
        } else {
          swatch.style.background = "linear-gradient(135deg, #36e0d6, #ff2a38)";
        }
        thumbEl = swatch;
      } else {
        const rawFirst = this.layerFrames.get(layer.id)?.[0]?.rgba;
        const thumbCanvas = document.createElement("canvas");
        thumbCanvas.className = "sc-layer-thumb" + (rawFirst ? "" : " empty");
        drawRgbaBuf(thumbCanvas, rawFirst ?? createRgba(16, 16));
        thumbEl = thumbCanvas;
      }

      const meta = document.createElement("div");
      meta.className = "sc-layer-meta";
      const title = document.createElement("div");
      title.className = "sc-layer-title";
      title.textContent = layer.name;
      const sub = document.createElement("div");
      sub.className = "sc-layer-sub";
      sub.textContent = summarizeLayer(layer, this.sceneDef.layers);
      meta.append(title, sub);
      left.append(thumbEl, meta);

      const actions = document.createElement("div");
      actions.className = "sc-layer-actions";

      const visBtn = document.createElement("button");
      visBtn.type = "button";
      visBtn.className = "btn btn-xs" + (layer.enabled ? " active" : "");
      visBtn.textContent = layer.enabled ? t("sc.visBtnShow") : t("sc.visBtnHide");
      visBtn.title = t("sc.visBtnTitle");
      visBtn.onclick = (e) => {
        e.stopPropagation();
        layer.enabled = !layer.enabled;
        this.renderLayersList();
        this.markDirty();
      };

      const upBtn = document.createElement("button");
      upBtn.type = "button";
      upBtn.className = "btn btn-xs";
      upBtn.textContent = "↑";
      upBtn.title = t("sc.upBtnTitle");
      upBtn.onclick = (e) => {
        e.stopPropagation();
        layer.z_index += 1;
        this.renderLayersList();
        if (layer.id === this.selectedLayerId) {
          el<HTMLInputElement>("sc-l-z").value = String(layer.z_index);
        }
        this.markDirty();
      };

      const dnBtn = document.createElement("button");
      dnBtn.type = "button";
      dnBtn.className = "btn btn-xs";
      dnBtn.textContent = "↓";
      dnBtn.title = t("sc.dnBtnTitle");
      dnBtn.onclick = (e) => {
        e.stopPropagation();
        layer.z_index -= 1;
        this.renderLayersList();
        if (layer.id === this.selectedLayerId) {
          el<HTMLInputElement>("sc-l-z").value = String(layer.z_index);
        }
        this.markDirty();
      };

      const dupBtn = document.createElement("button");
      dupBtn.type = "button";
      dupBtn.className = "btn btn-xs";
      dupBtn.textContent = t("sc.stageDupShort");
      dupBtn.title = t("sc.dupBtnTitle");
      dupBtn.onclick = (e) => {
        e.stopPropagation();
        this.duplicateLayer(layer.id);
      };

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "btn btn-xs btn-danger";
      delBtn.textContent = "×";
      delBtn.title = t("sc.delBtnTitle");
      delBtn.onclick = (e) => {
        e.stopPropagation();
        this.sceneDef.layers = this.sceneDef.layers.filter((l) => l.id !== layer.id);
        this.layerFrames.delete(layer.id);
        this.flatFramesBackup.delete(layer.id);
        if (this.selectedLayerId === layer.id) {
          this.selectedLayerId = this.sceneDef.layers[0]?.id ?? "";
          this.selectedStageIdx = 0;
        }
        this.renderAll();
      };

      actions.append(visBtn, upBtn, dnBtn, dupBtn, delBtn);
      row.append(left, actions);
      wrap.appendChild(row);
    }
  }

  private renderBuiltinAssets(): void {
    const wrap = el("sc-builtin-assets");
    wrap.innerHTML = "";
    const filtered =
      this.activeAssetCategory === "all"
        ? this.assets
        : this.assets.filter((a) => a.category === this.activeAssetCategory);

    for (const asset of filtered) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "sc-asset-chip";
      const cvs = document.createElement("canvas");
      drawRgbaBuf(cvs, asset.frames[0].rgba);
      const displayAssetName = builtinAssetName(asset.id, asset.name);
      const span = document.createElement("span");
      span.textContent = t("modal.assetItem", { name: displayAssetName, count: asset.frames.length });
      btn.append(cvs, span);
      btn.onclick = () => this.addLayerFromFrames(displayAssetName, asset.frames);
      wrap.appendChild(btn);
    }
  }

  // ==================== INLINE TRIAL SLIDERS ====================

  private syncMetricSliderDisplays(metricKey: string): void {
    const entry = this.host.simMetrics[metricKey];
    const meta = STANDARD_METRICS.find((m) => m.key === metricKey);
    if (!entry || !meta) return;

    document.querySelectorAll<HTMLInputElement>(`input[data-sim-range="${metricKey}"]`).forEach((inp) => {
      if (document.activeElement !== inp) {
        inp.value = String(entry.value);
      }
    });
    document.querySelectorAll<HTMLInputElement>(`input[data-sim-avail="${metricKey}"]`).forEach((chk) => {
      if (document.activeElement !== chk) {
        chk.checked = entry.available;
      }
    });
    document.querySelectorAll<HTMLElement>(`[data-sim-val="${metricKey}"]`).forEach((lbl) => {
      lbl.textContent = `${entry.value}${meta.unit}`;
    });
  }

  private renderInlineSliderRow(metricKey: string, container: HTMLElement, rolePrefix: string): void {
    const meta = STANDARD_METRICS.find((m) => m.key === metricKey);
    const entry = this.host.simMetrics[metricKey];
    if (!meta || !entry) return;

    const row = document.createElement("div");
    row.className = "inline-sim-row";

    const top = document.createElement("div");
    top.className = "inline-sim-head";

    const lbl = document.createElement("label");
    lbl.className = "inline-check";
    const chk = document.createElement("input");
    chk.type = "checkbox";
    chk.checked = entry.available;
    chk.dataset.simAvail = metricKey;
    chk.onchange = () => {
      entry.available = chk.checked;
      this.syncMetricSliderDisplays(metricKey);
      this.renderStage(0);
    };
    const title = document.createElement("span");
    title.textContent = `${rolePrefix}${metricLabel(meta.key)}`;
    lbl.append(chk, title);

    const valStrong = document.createElement("strong");
    valStrong.dataset.simVal = metricKey;
    valStrong.textContent = `${entry.value}${meta.unit}`;
    top.append(lbl, valStrong);

    const range = document.createElement("input");
    range.type = "range";
    range.min = "0";
    range.max = String(meta.max);
    range.step = String(meta.step);
    range.value = String(entry.value);
    range.dataset.simRange = metricKey;
    range.oninput = () => {
      entry.available = true;
      entry.value = parseFloat(range.value);
      this.syncMetricSliderDisplays(metricKey);
      this.renderStage(0);
    };

    row.append(top, range);
    container.appendChild(row);
  }

  private renderLayerInlineSims(layer: SceneLayerDef): void {
    const isTint = (layer.kind ?? "sprite") === "tint";
    const primaryWrap = el("sc-l-metric-sim");
    primaryWrap.innerHTML = "";
    if (!isTint) {
      if (layer.metric) {
        this.renderInlineSliderRow(layer.metric, primaryWrap, t("sc.simPrefixTrial"));
        primaryWrap.classList.remove("hidden");
      } else {
        const emptyNote = document.createElement("div");
        emptyNote.className = "hint";
        emptyNote.textContent = t("sc.simStaticNote");
        primaryWrap.appendChild(emptyNote);
        primaryWrap.classList.remove("hidden");
      }
    }

    const effectiveTintMetric = isTint
      ? layer.metric || layer.tint_metric
      : layer.tint_palette !== "none"
        ? layer.tint_metric || layer.metric
        : null;
    const tintWrap = el("sc-l-tint-sim");
    tintWrap.innerHTML = "";
    if (isTint || layer.tint_palette !== "none") {
      if (!effectiveTintMetric) {
        const note = document.createElement("div");
        note.className = "hint";
        note.textContent = t("sc.simTintFixedNote");
        tintWrap.appendChild(note);
      } else if (!isTint && effectiveTintMetric === layer.metric) {
        const note = document.createElement("div");
        note.className = "hint";
        note.textContent = t("sc.simTintReuseNote", { metric: metricShortLabel(effectiveTintMetric) });
        tintWrap.appendChild(note);
      } else {
        this.renderInlineSliderRow(effectiveTintMetric, tintWrap, t("sc.simPrefixTint"));
      }
    }

    const opWrap = el("sc-l-opacity-sim");
    opWrap.innerHTML = "";
    if (!isTint && layer.opacity_metric) {
      if (layer.opacity_metric === layer.metric || layer.opacity_metric === effectiveTintMetric) {
        const note = document.createElement("div");
        note.className = "hint";
        note.textContent = t("sc.simOpReuseNote", { metric: metricShortLabel(layer.opacity_metric) });
        opWrap.appendChild(note);
      } else {
        this.renderInlineSliderRow(layer.opacity_metric, opWrap, t("sc.simPrefixOp"));
      }
    }
  }

  private renderCompositeInlineSims(): void {
    const box = el("sc-comp-sim-box");
    box.innerHTML = "";
    const keys = new Set<string>();
    for (const r of this.sceneDef.composite_rules) {
      for (const c of r.conditions) {
        if (c.metric) keys.add(c.metric);
      }
    }
    if (keys.size === 0) {
      const note = document.createElement("div");
      note.className = "hint";
      note.textContent = t("sc.compEmptySim");
      box.appendChild(note);
      return;
    }
    for (const key of keys) {
      this.renderInlineSliderRow(key, box, t("sc.simPrefixComp"));
    }
  }

  // ==================== INSPECTOR CONDITIONAL DISCLOSURE ====================

  private updateTransformSummary(layer: SceneLayerDef): void {
    const pct = Math.round(layer.opacity * 100);
    el("sc-l-transform-summary").textContent = t("sc.transformSummary", {
      x: layer.x,
      y: layer.y,
      scale: layer.scale,
      z: layer.z_index,
      pct
    });
  }

  private syncLayerConditionalUi(layer: SceneLayerDef): void {
    const isTint = (layer.kind ?? "sprite") === "tint";
    el("sc-tint-inspector-group").classList.toggle("hidden", !isTint);
    el("sc-sprite-inspector-group").classList.toggle("hidden", isTint);

    if (isTint) {
      const isCustomTint = layer.tint_palette === "custom";
      el("sc-l-tint-preset-range").classList.toggle("hidden", isCustomTint);
      el("sc-l-tint-custom-wrap").classList.toggle("hidden", !isCustomTint);
      this.updateTintPreviewBar(layer);
      return;
    }

    const hasMetric = layer.metric !== null;
    const isStageAnim = hasMetric && layer.playback === "stage_anim";

    el("sc-l-playback-wrap").classList.toggle("hidden", !hasMetric);
    el("sc-flat-frames-section").classList.toggle("hidden", isStageAnim);
    el("sc-l-stages-wrap").classList.toggle("hidden", !isStageAnim);
    el("sc-vis-wrap").classList.toggle("hidden", isStageAnim);

    el("sc-l-speed-row").classList.toggle("hidden", !hasMetric || layer.playback !== "speed");
    el("sc-l-level-row").classList.toggle("hidden", !hasMetric || layer.playback !== "level_frame");

    const visMode = inferVisMode(layer);
    el<HTMLSelectElement>("sc-l-vis-mode").value = visMode;
    el("sc-l-vgte-wrap").classList.toggle("hidden", visMode !== "gte" && visMode !== "range");
    el("sc-l-vlte-wrap").classList.toggle("hidden", visMode !== "lte" && visMode !== "range");

    const opActive = layer.opacity_metric !== null;
    const opBtn = el("btn-toggle-opacity");
    opBtn.classList.toggle("active", opActive);
    opBtn.textContent = opActive ? t("sc.fxOpacityOn") : t("sc.fxOpacityOff");
    el("sc-l-op-details").classList.toggle("hidden", !opActive);

    this.updateTransformSummary(layer);
  }

  private getPresetStopsForRange(palette: TintPalette, range: [number, number]): TintStopDef[] {
    const lo = Number.isFinite(range[0]) ? range[0] : 45;
    const hi = Number.isFinite(range[1]) && range[1] > lo ? range[1] : lo + 40;
    const mid = Math.round((lo + hi) * 5) / 10;
    if (palette === "cool_blue") {
      return [
        { value: lo, color: "#48b8ff", strength: 0 },
        { value: hi, color: "#48b8ff", strength: 0.45 }
      ];
    }
    if (palette === "neon_purple") {
      return [
        { value: lo, color: "#ca60ff", strength: 0 },
        { value: hi, color: "#ca60ff", strength: 0.46 }
      ];
    }
    if (palette === "alert_red") {
      return [
        { value: lo, color: "#ff3a36", strength: 0 },
        { value: hi, color: "#ff3a36", strength: 0.52 }
      ];
    }
    if (palette === "eco_green") {
      const cut = Math.round((lo + (hi - lo) * 0.65) * 10) / 10;
      return [
        { value: lo, color: "#38da8a", strength: 0.34 },
        { value: cut, color: "#38da8a", strength: 0.38 },
        { value: hi, color: "#fa4e30", strength: 0.54 }
      ];
    }
    return [
      { value: lo, color: "#ffaf40", strength: 0 },
      { value: mid, color: "#ff822c", strength: 0.24 },
      { value: hi, color: "#ff382c", strength: 0.58 }
    ];
  }

  private updateTintPreviewBar(layer: SceneLayerDef): void {
    const bar = el("sc-l-tint-bar");
    const stops =
      layer.tint_palette === "custom"
        ? [...(layer.tint_stops ?? [])].sort((a, b) => a.value - b.value)
        : this.getPresetStopsForRange(layer.tint_palette, layer.tint_range);

    if (stops.length === 0) {
      bar.style.background = "rgba(255, 255, 255, 0.08)";
      return;
    }
    if (stops.length === 1) {
      const hex = stops[0].color || "#ff3a2c";
      bar.style.background = hex;
      return;
    }
    const minV = stops[0].value;
    const span = Math.max(1e-6, stops[stops.length - 1].value - minV);
    const cssStops = stops.map((s) => {
      const pct = Math.max(0, Math.min(100, ((s.value - minV) / span) * 100));
      const alpha = Math.max(0.18, Math.min(1, s.strength));
      const hex = s.color.replace("#", "");
      const r = parseInt(hex.slice(0, 2), 16) || 255;
      const g = parseInt(hex.slice(2, 4), 16) || 96;
      const b = parseInt(hex.slice(4, 6), 16) || 64;
      return `rgba(${r}, ${g}, ${b}, ${alpha.toFixed(2)}) ${pct.toFixed(1)}%`;
    });
    bar.style.background = `linear-gradient(90deg, ${cssStops.join(", ")})`;
  }

  private renderTintStopsEditor(layer: SceneLayerDef): void {
    const list = el("sc-l-tint-stops-list");
    list.innerHTML = "";
    const stops = layer.tint_stops ?? [];
    const effMetric =
      (layer.kind ?? "sprite") === "tint" ? layer.metric || layer.tint_metric : layer.tint_metric || layer.metric;
    const unit = STANDARD_METRICS.find((m) => m.key === effMetric)?.unit ?? "";

    stops.forEach((stop, idx) => {
      const row = document.createElement("div");
      row.className = "sc-tint-stop-row";

      const colorInp = document.createElement("input");
      colorInp.type = "color";
      colorInp.className = "sc-tint-color-inp";
      colorInp.value = /^#[0-9a-fA-F]{6}$/.test(stop.color) ? stop.color : "#ff3a2c";
      colorInp.title = t("sc.tintStopColorTitle");
      colorInp.oninput = () => {
        stop.color = colorInp.value;
        this.updateTintPreviewBar(layer);
        this.markDirty();
      };

      const valWrap = document.createElement("label");
      valWrap.className = "sc-tint-stop-field";
      const valLbl = document.createElement("span");
      valLbl.textContent = unit ? t("sc.tintStopValUnit", { unit }) : t("sc.tintStopVal");
      const valInp = document.createElement("input");
      valInp.type = "number";
      valInp.step = "1";
      valInp.value = String(stop.value);
      valInp.oninput = () => {
        const v = parseFloat(valInp.value);
        if (Number.isFinite(v)) {
          stop.value = v;
          this.updateTintPreviewBar(layer);
          this.markDirty();
        }
      };
      valWrap.append(valLbl, valInp);

      const strWrap = document.createElement("label");
      strWrap.className = "sc-tint-stop-field";
      const strLbl = document.createElement("span");
      strLbl.textContent = t("sc.tintStopStr");
      const strInp = document.createElement("input");
      strInp.type = "number";
      strInp.min = "0";
      strInp.max = "100";
      strInp.step = "5";
      strInp.value = String(Math.round(stop.strength * 100));
      strInp.title = t("sc.tintStopStrTitle");
      strInp.oninput = () => {
        const pct = parseFloat(strInp.value);
        if (Number.isFinite(pct)) {
          stop.strength = Math.max(0, Math.min(1, pct / 100));
          this.updateTintPreviewBar(layer);
          this.markDirty();
        }
      };
      strWrap.append(strLbl, strInp);

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "btn btn-xs btn-danger";
      delBtn.textContent = "×";
      delBtn.disabled = stops.length <= 1;
      delBtn.title = t("sc.tintStopDelTitle");
      delBtn.onclick = () => {
        if (stops.length <= 1) return;
        stops.splice(idx, 1);
        this.renderTintStopsEditor(layer);
        this.updateTintPreviewBar(layer);
        this.markDirty();
      };

      row.append(colorInp, valWrap, strWrap, delBtn);
      list.appendChild(row);
    });
  }

  private renderLayerInspector(): void {
    const layer = this.selectedLayer();
    if (!layer) return;

    const isTint = (layer.kind ?? "sprite") === "tint";
    el<HTMLInputElement>("sc-l-name").value = layer.name;
    el<HTMLInputElement>("sc-l-x").value = String(layer.x);
    el<HTMLInputElement>("sc-l-y").value = String(layer.y);
    el<HTMLInputElement>("sc-l-scale").value = String(layer.scale);
    el<HTMLInputElement>("sc-l-z").value = String(layer.z_index);
    el<HTMLInputElement>("sc-t-z").value = String(layer.z_index);
    el<HTMLInputElement>("sc-l-opacity").value = String(Math.round(layer.opacity * 100));

    if (isTint) {
      const targetSel = el<HTMLSelectElement>("sc-t-target");
      targetSel.innerHTML = "";
      const allOpt = document.createElement("option");
      allOpt.value = "__all__";
      allOpt.textContent = t("sc.tintTargetAll");
      targetSel.appendChild(allOpt);
      const spriteLayers = this.sceneDef.layers.filter((l) => (l.kind ?? "sprite") !== "tint");
      for (const sp of spriteLayers) {
        const opt = document.createElement("option");
        opt.value = sp.id;
        opt.textContent = sp.name;
        targetSel.appendChild(opt);
      }
      const curTarget = (layer.target_layer_id ?? "").trim() || "__all__";
      if (curTarget !== "__all__" && !spriteLayers.some((l) => l.id === curTarget)) {
        const missingOpt = document.createElement("option");
        missingOpt.value = curTarget;
        missingOpt.textContent = `${curTarget} ${t("sc.tintTargetMissing")}`;
        targetSel.appendChild(missingOpt);
      }
      targetSel.value = curTarget;

      this.fillMetricDropdown(
        el<HTMLSelectElement>("sc-l-tmetric"),
        t("sc.tintBindNone"),
        layer.metric || layer.tint_metric
      );
      const palSel = el<HTMLSelectElement>("sc-l-tpal");
      palSel.innerHTML = "";
      for (const pid of TINT_PALETTE_IDS) {
        if (pid === "none") continue;
        const o = document.createElement("option");
        o.value = pid;
        o.textContent = tintPaletteLabel(pid);
        palSel.appendChild(o);
      }
      palSel.value = layer.tint_palette === "none" ? "custom" : layer.tint_palette;
      el<HTMLInputElement>("sc-l-tmin").value = String(layer.tint_range[0]);
      el<HTMLInputElement>("sc-l-tmax").value = String(layer.tint_range[1]);
      layer.tint_stops = layer.tint_stops ?? [];
      this.renderTintStopsEditor(layer);
      this.syncLayerConditionalUi(layer);
      this.renderLayerInlineSims(layer);
      return;
    }

    this.fillMetricDropdown(
      el<HTMLSelectElement>("sc-l-metric"),
      t("sc.metricNone"),
      layer.metric
    );
    el<HTMLSelectElement>("sc-l-playback").value = layer.playback;
    const [fps0, fps1] = resolveLayerFpsRange(layer, this.layerFrames.get(layer.id));
    el<HTMLInputElement>("sc-l-spd0").value = String(fps0);
    el<HTMLInputElement>("sc-l-spd1").value = String(fps1);
    el<HTMLInputElement>("sc-l-lvl0").value = String(layer.level_range[0]);
    el<HTMLInputElement>("sc-l-lvl1").value = String(layer.level_range[1]);
    el<HTMLInputElement>("sc-l-vgte").value = layer.visible_gte === null ? "70" : String(layer.visible_gte);
    el<HTMLInputElement>("sc-l-vlte").value = layer.visible_lte === null ? "30" : String(layer.visible_lte);

    this.fillMetricDropdown(el<HTMLSelectElement>("sc-l-ometric"), t("sc.opSelectMetric"), layer.opacity_metric);
    el<HTMLInputElement>("sc-l-omin").value = String(layer.opacity_metric_range?.[0] ?? 0);
    el<HTMLInputElement>("sc-l-omax").value = String(layer.opacity_metric_range?.[1] ?? 100);
    el<HTMLInputElement>("sc-l-oa0").value = String(Math.round((layer.opacity_output_range?.[0] ?? 0.2) * 100));
    el<HTMLInputElement>("sc-l-oa1").value = String(Math.round((layer.opacity_output_range?.[1] ?? 1.0) * 100));

    this.syncLayerConditionalUi(layer);
    this.renderLayerInlineSims(layer);
    if (layer.metric !== null && layer.playback === "stage_anim") {
      this.renderStagesAccordion(layer);
    }

    // Flat frames list inside fixed Card 3 slot
    const framesWrap = el("sc-layer-frames");
    framesWrap.innerHTML = "";
    const frames = this.layerFrames.get(layer.id) ?? [];
    if (frames.length === 0) {
      const emptyDrop = document.createElement("div");
      emptyDrop.className = "sc-frames-empty-drop";
      emptyDrop.textContent = t("sc.framesEmptyDrop");
      emptyDrop.onclick = () => el<HTMLInputElement>("sc-add-frame-input").click();
      framesWrap.appendChild(emptyDrop);
    } else {
      frames.forEach((f, idx) => {
        const card = document.createElement("div");
        card.className = "sc-frame-chip";
        const cvs = document.createElement("canvas");
        drawRgbaBuf(cvs, f.rgba);

        const msInp = document.createElement("input");
        msInp.type = "number";
        msInp.min = "80";
        msInp.max = "5000";
        msInp.step = "40";
        msInp.value = String(f.ms);
        msInp.title = t("sc.frameMsTitle");
        msInp.onchange = () => {
          f.ms = Math.max(80, parseInt(msInp.value, 10) || 250);
          if (layer.frames[idx]) layer.frames[idx].ms = f.ms;
          this.markDirty();
        };

        const delBtn = document.createElement("button");
        delBtn.type = "button";
        delBtn.className = "btn btn-xs btn-danger";
        delBtn.textContent = t("sc.delShort");
        delBtn.onclick = () => {
          frames.splice(idx, 1);
          layer.frames = frames.map((item, fIdx) => ({
            file: `frame_${String(fIdx + 1).padStart(2, "0")}.png`,
            ms: item.ms
          }));
          this.renderLayerInspector();
          this.renderLayersList();
          this.markDirty();
        };

        card.append(cvs, msInp, delBtn);
        framesWrap.appendChild(card);
      });
    }
  }

  private renderCompositeRules(): void {
    this.renderCompositeInlineSims();
    const wrap = el("sc-rules-list");
    wrap.innerHTML = "";

    this.sceneDef.composite_rules.forEach((rule: CompositeRuleDef, rIdx: number) => {
      const card = document.createElement("div");
      card.className = "rule-card";

      const top = document.createElement("div");
      top.className = "rule-row-top";

      const enChk = document.createElement("input");
      enChk.type = "checkbox";
      enChk.checked = rule.enabled;
      enChk.onchange = () => {
        rule.enabled = enChk.checked;
        this.markDirty();
      };

      const nameInp = document.createElement("input");
      nameInp.type = "text";
      nameInp.value = rule.name;
      nameInp.oninput = () => {
        rule.name = nameInp.value;
        this.markDirty();
      };

      const matchSel = document.createElement("select");
      matchSel.innerHTML = `<option value="all">${t("sc.compMatchAll")}</option><option value="any">${t("sc.compMatchAny")}</option>`;
      matchSel.value = rule.match_mode;
      matchSel.onchange = () => {
        rule.match_mode = matchSel.value as "all" | "any";
        this.markDirty();
      };

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "btn btn-xs btn-danger";
      delBtn.textContent = t("sc.delete");
      delBtn.onclick = () => {
        this.sceneDef.composite_rules.splice(rIdx, 1);
        this.renderCompositeRules();
        this.markDirty();
      };

      top.append(enChk, nameInp, matchSel, delBtn);
      card.appendChild(top);

      // Conditions list
      const condWrap = document.createElement("div");
      condWrap.className = "sc-cond-list";
      rule.conditions.forEach((cond, cIdx) => {
        const crow = document.createElement("div");
        crow.className = "rule-row-top";

        const mSel = document.createElement("select");
        this.fillMetricDropdown(mSel, t("sc.compPickMetric"), cond.metric);
        mSel.onchange = () => {
          cond.metric = mSel.value || "cpu.usage";
          this.renderCompositeInlineSims();
          this.markDirty();
        };

        const opSel = document.createElement("select");
        opSel.innerHTML = `<option value="gte">≥</option><option value="lte">≤</option>`;
        opSel.value = cond.op;
        opSel.onchange = () => {
          cond.op = opSel.value as "gte" | "lte";
          this.markDirty();
        };

        const valInp = document.createElement("input");
        valInp.type = "number";
        valInp.value = String(cond.value);
        valInp.style.width = "64px";
        valInp.oninput = () => {
          cond.value = parseFloat(valInp.value) || 0;
          this.markDirty();
        };

        const rmCond = document.createElement("button");
        rmCond.type = "button";
        rmCond.className = "btn btn-xs";
        rmCond.textContent = "-";
        rmCond.disabled = rule.conditions.length <= 1;
        rmCond.onclick = () => {
          if (rule.conditions.length <= 1) return;
          rule.conditions.splice(cIdx, 1);
          this.renderCompositeRules();
          this.markDirty();
        };

        crow.append(mSel, opSel, valInp, rmCond);
        condWrap.appendChild(crow);
      });

      const addCond = document.createElement("button");
      addCond.type = "button";
      addCond.className = "btn btn-xs";
      addCond.textContent = t("sc.compAddCond");
      addCond.onclick = () => {
        rule.conditions.push({ metric: "mem.usage", op: "gte", value: 80 });
        this.renderCompositeRules();
        this.markDirty();
      };
      condWrap.appendChild(addCond);
      card.appendChild(condWrap);

      // Show layers checkboxes
      const layerPick = document.createElement("div");
      layerPick.className = "sc-rule-layers";
      const lbl = document.createElement("span");
      lbl.className = "muted-tag";
      lbl.textContent = t("sc.compShowLayers");
      layerPick.appendChild(lbl);
      if (this.sceneDef.layers.length === 0) {
        const emptyTag = document.createElement("span");
        emptyTag.className = "muted-tag";
        emptyTag.textContent = t("sc.compNoLayers");
        layerPick.appendChild(emptyTag);
      } else {
        for (const l of this.sceneDef.layers) {
          const chkWrap = document.createElement("label");
          chkWrap.className = "inline-check";
          const chk = document.createElement("input");
          chk.type = "checkbox";
          chk.checked = rule.show_layers.includes(l.id);
          chk.onchange = () => {
            if (chk.checked && !rule.show_layers.includes(l.id)) {
              rule.show_layers.push(l.id);
            } else if (!chk.checked) {
              rule.show_layers = rule.show_layers.filter((id) => id !== l.id);
            }
            this.markDirty();
          };
          const sp = document.createElement("span");
          sp.textContent = l.name;
          chkWrap.append(chk, sp);
          layerPick.appendChild(chkWrap);
        }
      }
      card.appendChild(layerPick);

      const extras = document.createElement("div");
      extras.className = "rule-row-top";
      const tintSel = document.createElement("select");
      const noneOpt = document.createElement("option");
      noneOpt.value = "";
      noneOpt.textContent = t("sc.compNoForceTint");
      tintSel.appendChild(noneOpt);
      for (const pid of TINT_PALETTE_IDS) {
        if (pid === "none" || pid === "custom") continue;
        const opt = document.createElement("option");
        opt.value = pid;
        opt.textContent = t("sc.compTintPrefix", { label: tintPaletteLabel(pid) });
        tintSel.appendChild(opt);
      }
      tintSel.value = rule.override_tint ?? "";
      tintSel.onchange = () => {
        rule.override_tint = (tintSel.value || null) as TintPalette | null;
        this.markDirty();
      };

      const haloLbl = document.createElement("label");
      haloLbl.className = "inline-check";
      const haloChk = document.createElement("input");
      haloChk.type = "checkbox";
      haloChk.checked = rule.trigger_alert_halo;
      haloChk.onchange = () => {
        rule.trigger_alert_halo = haloChk.checked;
        this.markDirty();
      };
      const haloTxt = document.createElement("span");
      haloTxt.textContent = t("sc.compAlertHalo");
      haloLbl.append(haloChk, haloTxt);

      extras.append(tintSel, haloLbl);
      card.appendChild(extras);

      wrap.appendChild(card);
    });
  }

  private renderSimulator(): void {
    const grid = el("sc-sim-grid");
    grid.innerHTML = "";
    for (const meta of STANDARD_METRICS) {
      const entry = this.host.simMetrics[meta.key];
      const card = document.createElement("div");
      card.className = "sim-card";

      const top = document.createElement("div");
      top.className = "sim-card-top";
      const lbl = document.createElement("label");
      lbl.className = "inline-check";
      const chk = document.createElement("input");
      chk.type = "checkbox";
      chk.checked = entry.available;
      chk.dataset.simAvail = meta.key;
      chk.onchange = () => {
        entry.available = chk.checked;
        this.syncMetricSliderDisplays(meta.key);
        this.renderStage(0);
      };
      const nameSpan = document.createElement("span");
      nameSpan.textContent = metricLabel(meta.key);
      lbl.append(chk, nameSpan);

      const valStrong = document.createElement("strong");
      valStrong.dataset.simVal = meta.key;
      valStrong.textContent = `${entry.value}${meta.unit}`;
      top.append(lbl, valStrong);

      const range = document.createElement("input");
      range.type = "range";
      range.min = "0";
      range.max = String(meta.max);
      range.step = String(meta.step);
      range.value = String(entry.value);
      range.dataset.simRange = meta.key;
      range.oninput = () => {
        entry.available = true;
        entry.value = parseFloat(range.value);
        this.syncMetricSliderDisplays(meta.key);
        this.renderStage(0);
      };

      card.append(top, range);
      grid.appendChild(card);
    }
  }

  private getVisibleLayerIdsForHitTest(snap: SimSnapshotMap): Set<string> {
    const forcedShow = new Set<string>();
    const forcedHide = new Set<string>();
    for (const rule of this.sceneDef.composite_rules) {
      if (!rule.enabled || rule.conditions.length === 0) continue;
      let allHit = true;
      let anyHit = false;
      for (const c of rule.conditions) {
        const r = snap[c.metric];
        const hit = Boolean(r && r.available && (c.op === "gte" ? r.value >= c.value : r.value <= c.value));
        if (hit) anyHit = true;
        else allHit = false;
      }
      const matched = rule.match_mode === "all" ? allHit : anyHit;
      if (matched) {
        rule.show_layers.forEach((id) => forcedShow.add(id));
        rule.hide_layers.forEach((id) => forcedHide.add(id));
      }
    }

    const visible = new Set<string>();
    for (const layer of this.sceneDef.layers) {
      if ((layer.kind ?? "sprite") === "tint") continue;
      if (!layer.enabled || forcedHide.has(layer.id)) continue;
      const isForced = forcedShow.has(layer.id);
      if (layer.only_when_composite && !isForced) continue;
      let reading = layer.metric ? snap[layer.metric] : undefined;
      if ((!reading || !reading.available) && layer.fallback) {
        reading = snap[layer.fallback];
      }
      const hasVal = Boolean(reading && reading.available);
      const val = reading && reading.available ? reading.value : 0;
      if (!isForced) {
        if (layer.visible_gte !== null && (!hasVal || val < layer.visible_gte)) continue;
        if (layer.visible_lte !== null && (!hasVal || val > layer.visible_lte)) continue;
        if (layer.playback === "stage_anim" && layer.stages.length > 0) {
          const stIdx = this.activeStageIndexForLayer(layer, snap);
          if (stIdx === null || !layer.stages[stIdx] || layer.stages[stIdx].frame_count <= 0) continue;
        }
      }
      visible.add(layer.id);
    }
    return visible;
  }

  public tick(nowMs: number): void {
    const dt = Math.min(200, Math.max(0, nowMs - this.lastTickMs));
    this.lastTickMs = nowMs;

    if (!el("modal-spritesheet").classList.contains("hidden") && this.ssPreviewFrames.length > 1) {
      this.ssPreviewAccMs += dt;
      const stepMs = this.ssStepMs();
      if (this.ssPreviewAccMs >= stepMs) {
        this.ssPreviewAccMs %= stepMs;
        this.ssPreviewIdx = (this.ssPreviewIdx + 1) % this.ssPreviewFrames.length;
        this.drawSpriteSheetPreviewFrame();
      }
    }

    if (this.playing && this.sceneDef.layers.length > 0) {
      this.renderStage(dt);
    }
  }

  public renderStage(dtMs: number): void {
    const snap = this.buildSimSnapshot();
    const out = this.engine.render(this.sceneDef, this.layerFrames, snap, dtMs);
    const scale = this.getEffectiveScale();

    const canvas = el<HTMLCanvasElement>("sc-stage-canvas");
    const targetW = this.sceneDef.width * scale;
    const targetH = this.sceneDef.height * scale;
    if (canvas.width !== targetW || canvas.height !== targetH) {
      canvas.width = targetW;
      canvas.height = targetH;
    }

    const ctx = canvas.getContext("2d");
    if (ctx) {
      const off = document.createElement("canvas");
      off.width = out.canvas.width;
      off.height = out.canvas.height;
      const offCtx = off.getContext("2d");
      if (offCtx) {
        offCtx.putImageData(
          new ImageData(new Uint8ClampedArray(out.canvas.data), out.canvas.width, out.canvas.height),
          0,
          0
        );
        ctx.imageSmoothingEnabled = false;
        ctx.clearRect(0, 0, targetW, targetH);
        if (out.isAlert || out.isHot) {
          ctx.fillStyle = out.isAlert ? "rgba(255, 68, 56, 0.16)" : "rgba(255, 148, 54, 0.12)";
          ctx.fillRect(0, 0, targetW, targetH);
        }
        ctx.drawImage(off, 0, 0, targetW, targetH);
      }

      if (this.stageGrid) {
        ctx.strokeStyle =
          this.stageTheme === "light" ? "rgba(20, 30, 50, 0.10)" : "rgba(255, 255, 255, 0.08)";
        ctx.lineWidth = 1;
        ctx.beginPath();
        for (let gx = 16; gx < this.sceneDef.width; gx += 16) {
          const px = gx * scale + 0.5;
          ctx.moveTo(px, 0);
          ctx.lineTo(px, targetH);
        }
        for (let gy = 16; gy < this.sceneDef.height; gy += 16) {
          const py = gy * scale + 0.5;
          ctx.moveTo(0, py);
          ctx.lineTo(targetW, py);
        }
        ctx.stroke();
      }

      const visibleIds = this.getVisibleLayerIdsForHitTest(snap);
      const sel = this.selectedLayer();
      if (sel && visibleIds.has(sel.id)) {
        const f0 = this.getPreviewFrameForLayer(sel, snap);
        if (f0) {
          const lw = f0.width * sel.scale * scale;
          const lh = f0.height * sel.scale * scale;
          ctx.save();
          ctx.strokeStyle = "#36d7cf";
          ctx.lineWidth = 1.5;
          ctx.setLineDash([4, 3]);
          ctx.strokeRect(sel.x * scale + 0.5, sel.y * scale + 0.5, lw, lh);
          ctx.restore();
        }
      }
    }

    const badges = el("sc-comp-badges");
    badges.innerHTML = "";
    if (out.activeComposites.length > 0) {
      for (const name of out.activeComposites) {
        const sp = document.createElement("span");
        sp.className = "badge active";
        sp.textContent = t("sc.badgeTriggered", { name });
        badges.appendChild(sp);
      }
    }
    const selInfo = this.selectedLayer();
    const extra = out.isAlert ? t("sc.statusAlert") : out.isHot ? t("sc.statusHot") : "";
    el("sc-status-line").textContent =
      this.sceneDef.layers.length === 0
        ? t("sc.statusEmpty", { w: this.sceneDef.width, h: this.sceneDef.height, scale })
        : t("sc.statusActive", {
            w: this.sceneDef.width,
            h: this.sceneDef.height,
            scale,
            name: selInfo?.name ?? "--",
            extra
          });

    this.refreshStageActiveDots();
  }

  private refreshExport(): void {
    const warnEl = el("sc-export-empty-warn");
    const blockReason = this.getExportBlockReason();
    warnEl.classList.toggle("hidden", blockReason === null);
    if (blockReason) warnEl.textContent = blockReason;

    el<HTMLButtonElement>("btn-sc-export-zip").disabled = blockReason !== null;
    el<HTMLButtonElement>("btn-sc-export-dir").disabled = blockReason !== null;

    if (blockReason) {
      el("sc-export-stats").textContent = t("modal.exportBlockedStats", {
        w: this.sceneDef.width,
        h: this.sceneDef.height,
        layers: this.sceneDef.layers.length
      });
      el("sc-manifest-preview").textContent = `(${blockReason})`;
      return;
    }

    const built = this.getBuiltPack();
    const kb = (built.zipBytes.length / 1024).toFixed(1);
    el("sc-export-stats").textContent = t("modal.exportStats", {
      w: this.sceneDef.width,
      h: this.sceneDef.height,
      layers: this.sceneDef.layers.length,
      rules: this.sceneDef.composite_rules.length,
      kb
    });
    el("sc-manifest-preview").textContent = built.manifestJson;
  }

  private syncInspectorTabs(): void {
    el("btn-insp-layer").classList.toggle("active", this.inspectorTab === "layer");
    el("btn-insp-composite").classList.toggle("active", this.inspectorTab === "composite");
    el("panel-insp-layer").classList.toggle("hidden", this.inspectorTab !== "layer");
    el("panel-insp-composite").classList.toggle("hidden", this.inspectorTab !== "composite");
  }

  public bindEvents(): void {
    // Stage toolbar dimensions & zoom
    document.querySelectorAll<HTMLButtonElement>("#sc-size-presets button").forEach((btn) => {
      btn.onclick = () => {
        this.sceneDef.width = Number(btn.dataset.w) || 64;
        this.sceneDef.height = Number(btn.dataset.h) || 64;
        this.syncCanvasControls();
        this.markDirty();
      };
    });

    el<HTMLInputElement>("sc-width").onchange = (e) => {
      this.sceneDef.width = Math.min(256, Math.max(32, parseInt((e.target as HTMLInputElement).value, 10) || 64));
      this.syncCanvasControls();
      this.markDirty();
    };
    el<HTMLInputElement>("sc-height").onchange = (e) => {
      this.sceneDef.height = Math.min(256, Math.max(32, parseInt((e.target as HTMLInputElement).value, 10) || 64));
      this.syncCanvasControls();
      this.markDirty();
    };
    el<HTMLSelectElement>("sc-zoom").onchange = (e) => {
      this.zoomMode = (e.target as HTMLSelectElement).value as "auto" | "3" | "4" | "5";
      this.renderStage(0);
    };

    el("btn-sc-bg").onclick = () => {
      this.stageTheme = this.stageTheme === "dark" ? "light" : "dark";
      const wrap = el("sc-stage-wrap");
      wrap.classList.toggle("dark", this.stageTheme === "dark");
      wrap.classList.toggle("light", this.stageTheme === "light");
      this.renderStage(0);
    };
    el("btn-sc-grid").onclick = () => {
      this.stageGrid = !this.stageGrid;
      el("btn-sc-grid").classList.toggle("active", this.stageGrid);
      this.renderStage(0);
    };
    el("btn-sc-play").onclick = () => {
      this.playing = !this.playing;
      el("btn-sc-play").textContent = this.playing ? t("sc.pause") : t("sc.play");
    };

    // Direct pixel-alpha stage hit-testing & drag
    const stageCvs = el<HTMLCanvasElement>("sc-stage-canvas");
    stageCvs.onmousedown = (e) => {
      if (this.sceneDef.layers.length === 0) return;
      const rect = stageCvs.getBoundingClientRect();
      const effScale = this.getEffectiveScale();
      const cssScaleX = stageCvs.width > 0 ? rect.width / stageCvs.width : 1;
      const cssScaleY = stageCvs.height > 0 ? rect.height / stageCvs.height : 1;
      const lx = (e.clientX - rect.left) / (effScale * cssScaleX);
      const ly = (e.clientY - rect.top) / (effScale * cssScaleY);

      const snap = this.buildSimSnapshot();
      const visibleIds = this.getVisibleLayerIdsForHitTest(snap);
      const topDown = [...this.sceneDef.layers].sort((a, b) => b.z_index - a.z_index);
      const hit = topDown.find((layer) => {
        if (!visibleIds.has(layer.id)) return false;
        const f0 = this.getPreviewFrameForLayer(layer, snap);
        if (!f0) return false;
        const lw = f0.width * layer.scale;
        const lh = f0.height * layer.scale;
        if (lx < layer.x || lx > layer.x + lw || ly < layer.y || ly > layer.y + lh) return false;
        const sx = Math.min(f0.width - 1, Math.max(0, Math.floor((lx - layer.x) / layer.scale)));
        const sy = Math.min(f0.height - 1, Math.max(0, Math.floor((ly - layer.y) / layer.scale)));
        for (let oy = -1; oy <= 1; oy++) {
          const py = sy + oy;
          if (py < 0 || py >= f0.height) continue;
          for (let ox = -1; ox <= 1; ox++) {
            const px = sx + ox;
            if (px < 0 || px >= f0.width) continue;
            if (f0.data[(py * f0.width + px) * 4 + 3] > 16) return true;
          }
        }
        return false;
      });

      if (!hit) return;

      if (this.selectedLayerId !== hit.id || this.inspectorTab !== "layer") {
        this.selectedLayerId = hit.id;
        this.selectedStageIdx = 0;
        this.inspectorTab = "layer";
        this.syncInspectorTabs();
        this.renderLayersList();
        this.renderLayerInspector();
        this.renderStage(0);
      }

      this.draggingLayer = true;
      this.dragStartClientX = e.clientX;
      this.dragStartClientY = e.clientY;
      this.dragOrigX = hit.x;
      this.dragOrigY = hit.y;
    };

    window.addEventListener("mousemove", (e) => {
      if (!this.draggingLayer) return;
      const sel = this.selectedLayer();
      if (!sel) return;
      const rect = stageCvs.getBoundingClientRect();
      const effScale = this.getEffectiveScale();
      const cssScaleX = stageCvs.width > 0 ? rect.width / stageCvs.width : 1;
      const cssScaleY = stageCvs.height > 0 ? rect.height / stageCvs.height : 1;
      const dx = Math.round((e.clientX - this.dragStartClientX) / (effScale * cssScaleX));
      const dy = Math.round((e.clientY - this.dragStartClientY) / (effScale * cssScaleY));
      sel.x = this.dragOrigX + dx;
      sel.y = this.dragOrigY + dy;
      el<HTMLInputElement>("sc-l-x").value = String(sel.x);
      el<HTMLInputElement>("sc-l-y").value = String(sel.y);
      this.updateTransformSummary(sel);
      this.renderStage(0);
    });
    window.addEventListener("mouseup", () => {
      if (this.draggingLayer) {
        this.draggingLayer = false;
        this.markDirty();
      }
    });

    // Empty canvas CTA & Add layer trigger
    el("btn-sc-empty-add").onclick = () => this.createEmptyLayer();
    el("btn-sc-empty-builtin").onclick = () => this.openBuiltinAssetsModal();
    el("btn-sc-empty-tpl").onclick = () => this.openStartModal();
    el("btn-sc-add-layer").onclick = () => this.createEmptyLayer();
    el("btn-sc-add-tint").onclick = () => this.createTintLayer();
    el("btn-sc-add-builtin").onclick = () => this.openBuiltinAssetsModal();

    // Inspector tabs
    el("btn-insp-layer").onclick = () => {
      this.inspectorTab = "layer";
      this.syncInspectorTabs();
    };
    el("btn-insp-composite").onclick = () => {
      this.inspectorTab = "composite";
      this.syncInspectorTabs();
    };

    // Layer edits (preserve active input focus)
    const onLayerFieldEdit = (fn: (l: SceneLayerDef) => void) => {
      const l = this.selectedLayer();
      if (!l) return;
      fn(l);
      this.updateTransformSummary(l);
      this.renderLayersList();
      this.markDirty();
    };
    el<HTMLInputElement>("sc-l-name").oninput = (e) =>
      onLayerFieldEdit((l) => {
        l.name = (e.target as HTMLInputElement).value;
      });
    el<HTMLInputElement>("sc-l-x").oninput = (e) =>
      onLayerFieldEdit((l) => {
        l.x = parseInt((e.target as HTMLInputElement).value, 10) || 0;
      });
    el<HTMLInputElement>("sc-l-y").oninput = (e) =>
      onLayerFieldEdit((l) => {
        l.y = parseInt((e.target as HTMLInputElement).value, 10) || 0;
      });
    el<HTMLInputElement>("sc-l-scale").oninput = (e) =>
      onLayerFieldEdit((l) => {
        l.scale = Math.min(8, Math.max(0.25, parseFloat((e.target as HTMLInputElement).value) || 1));
      });
    el<HTMLInputElement>("sc-l-z").oninput = (e) =>
      onLayerFieldEdit((l) => {
        l.z_index = parseInt((e.target as HTMLInputElement).value, 10) || 0;
      });
    el<HTMLInputElement>("sc-l-opacity").oninput = (e) =>
      onLayerFieldEdit((l) => {
        l.opacity = Math.min(1, Math.max(0, (parseFloat((e.target as HTMLInputElement).value) || 100) / 100));
      });

    el("btn-sc-z-bottom").onclick = () =>
      onLayerFieldEdit((l) => {
        const minZ = this.sceneDef.layers.reduce((m, x) => Math.min(m, x.z_index), 0);
        l.z_index = minZ - 1;
        el<HTMLInputElement>("sc-l-z").value = String(l.z_index);
      });
    el("btn-sc-z-top").onclick = () =>
      onLayerFieldEdit((l) => {
        const maxZ = this.sceneDef.layers.reduce((m, x) => Math.max(m, x.z_index), 0);
        l.z_index = maxZ + 1;
        el<HTMLInputElement>("sc-l-z").value = String(l.z_index);
      });
    el("btn-sc-fit-canvas").onclick = () =>
      onLayerFieldEdit((l) => {
        l.x = 0;
        l.y = 0;
        l.scale = 1;
        el<HTMLInputElement>("sc-l-x").value = "0";
        el<HTMLInputElement>("sc-l-y").value = "0";
        el<HTMLInputElement>("sc-l-scale").value = "1";
      });

    el<HTMLSelectElement>("sc-l-metric").onchange = (e) => {
      const l = this.selectedLayer();
      if (!l) return;
      l.metric = (e.target as HTMLSelectElement).value || null;
      if (l.metric === null && l.playback !== "loop") {
        if (l.playback === "stage_anim") {
          this.leaveStageAnimMode(l);
        }
        l.playback = "loop";
        this.renderLayerInspector();
      } else {
        this.ensureMetricAvailable(l.metric);
        this.syncLayerConditionalUi(l);
        this.renderLayerInlineSims(l);
        if (l.tint_palette === "custom" && l.tint_metric === null) {
          this.renderTintStopsEditor(l);
        }
        if (l.metric !== null && l.playback === "stage_anim") {
          this.renderStagesAccordion(l);
        }
      }
      this.renderLayersList();
      this.markDirty();
    };
    el<HTMLSelectElement>("sc-l-playback").onchange = (e) => {
      const l = this.selectedLayer();
      if (!l) return;
      const prevMode = l.playback;
      const nextMode = (e.target as HTMLSelectElement).value as LayerPlaybackMode;
      l.playback = nextMode;
      if (nextMode === "stage_anim" && prevMode !== "stage_anim") {
        this.enterStageAnimMode(l);
      } else if (nextMode !== "stage_anim" && prevMode === "stage_anim") {
        this.leaveStageAnimMode(l);
      }
      if (nextMode === "stage_anim") {
        this.ensureMetricAvailable(l.metric);
      }
      this.renderLayerInspector();
      this.renderLayersList();
      this.markDirty();
    };
    el<HTMLInputElement>("sc-l-spd0").oninput = (e) =>
      onLayerFieldEdit((l) => {
        const [, hi] = resolveLayerFpsRange(l, this.layerFrames.get(l.id));
        const lo = Math.max(0.5, Math.min(10, parseFloat((e.target as HTMLInputElement).value) || 0.5));
        l.fps_range = [Math.round(lo * 10) / 10, Math.round(Math.max(lo, hi) * 10) / 10];
      });
    el<HTMLInputElement>("sc-l-spd1").oninput = (e) =>
      onLayerFieldEdit((l) => {
        const [lo] = resolveLayerFpsRange(l, this.layerFrames.get(l.id));
        const hi = Math.max(lo, Math.min(10, parseFloat((e.target as HTMLInputElement).value) || lo));
        l.fps_range = [Math.round(lo * 10) / 10, Math.round(hi * 10) / 10];
      });
    el<HTMLInputElement>("sc-l-lvl0").oninput = (e) =>
      onLayerFieldEdit((l) => {
        l.level_range[0] = parseFloat((e.target as HTMLInputElement).value) || 0;
      });
    el<HTMLInputElement>("sc-l-lvl1").oninput = (e) =>
      onLayerFieldEdit((l) => {
        l.level_range[1] = parseFloat((e.target as HTMLInputElement).value) || 100;
      });

    el<HTMLSelectElement>("sc-l-vis-mode").onchange = (e) =>
      onLayerFieldEdit((l) => {
        const mode = (e.target as HTMLSelectElement).value as VisMode;
        if (mode === "always") {
          l.only_when_composite = false;
          l.visible_gte = null;
          l.visible_lte = null;
        } else if (mode === "gte") {
          l.only_when_composite = false;
          l.visible_gte = parseFloat(el<HTMLInputElement>("sc-l-vgte").value) || l.visible_gte || 70;
          l.visible_lte = null;
          el<HTMLInputElement>("sc-l-vgte").value = String(l.visible_gte);
        } else if (mode === "lte") {
          l.only_when_composite = false;
          l.visible_gte = null;
          l.visible_lte = parseFloat(el<HTMLInputElement>("sc-l-vlte").value) || l.visible_lte || 30;
          el<HTMLInputElement>("sc-l-vlte").value = String(l.visible_lte);
        } else if (mode === "range") {
          l.only_when_composite = false;
          l.visible_gte = parseFloat(el<HTMLInputElement>("sc-l-vgte").value) || l.visible_gte || 40;
          l.visible_lte = parseFloat(el<HTMLInputElement>("sc-l-vlte").value) || l.visible_lte || 80;
          el<HTMLInputElement>("sc-l-vgte").value = String(l.visible_gte);
          el<HTMLInputElement>("sc-l-vlte").value = String(l.visible_lte);
        } else {
          l.only_when_composite = true;
          l.visible_gte = null;
          l.visible_lte = null;
        }
        this.syncLayerConditionalUi(l);
      });

    el<HTMLInputElement>("sc-l-vgte").oninput = (e) =>
      onLayerFieldEdit((l) => {
        const raw = (e.target as HTMLInputElement).value.trim();
        l.visible_gte = raw === "" ? null : parseFloat(raw);
      });
    el<HTMLInputElement>("sc-l-vlte").oninput = (e) =>
      onLayerFieldEdit((l) => {
        const raw = (e.target as HTMLInputElement).value.trim();
        l.visible_lte = raw === "" ? null : parseFloat(raw);
      });

    // StageAnim: Add new empty stage & stage image append
    el("btn-sc-add-stage").onclick = () => {
      const l = this.selectedLayer();
      if (!l) return;
      this.enterStageAnimMode(l);
      const slices = this.getStageSlices(l);
      const lastStage = l.stages[l.stages.length - 1];
      const allLen = (this.layerFrames.get(l.id) ?? []).length;
      const maxVal = STANDARD_METRICS.find((m) => m.key === l.metric)?.max ?? 100;
      const stepVal = maxVal > 500 ? 500 : 25;
      const defaultMin = lastStage ? lastStage.min_value + stepVal : stepVal;
      const newStage: LayerStageDef = {
        name: t("sc.stageDefaultName", { n: l.stages.length + 1 }),
        min_value: Math.min(maxVal, Math.round(defaultMin)),
        frame_start: allLen,
        frame_count: 0,
        fps: 5
      };
      l.stages.push(newStage);
      slices.push([]);
      this.commitStageSlices(l, slices);
      this.selectedStageIdx = l.stages.length - 1;
      this.renderStagesAccordion(l);
      this.renderLayersList();
      this.markDirty();
    };

    el<HTMLInputElement>("sc-stage-add-input").onchange = async (e) => {
      const l = this.selectedLayer();
      const files = Array.from((e.target as HTMLInputElement).files ?? []);
      if (l && files.length > 0) {
        const fps = l.stages[this.activeStageUploadIdx]?.fps ?? 5;
        const ms = Math.max(80, Math.round(1000 / Math.max(0.5, fps)));
        const decoded = await this.decodeUploadFilesToFrames(files, ms);
        this.appendFramesToStage(l, this.activeStageUploadIdx, decoded);
      }
      (e.target as HTMLInputElement).value = "";
    };

    // Progressive Pill Toggle for Opacity
    el("btn-toggle-opacity").onclick = () => {
      const l = this.selectedLayer();
      if (!l) return;
      if (l.opacity_metric === null) {
        l.opacity_metric = l.metric ?? "mem.usage";
        this.ensureMetricAvailable(l.opacity_metric);
        l.opacity_metric_range = l.opacity_metric_range ?? [0, 100];
        l.opacity_output_range = l.opacity_output_range ?? [0.2, 1.0];
        el<HTMLSelectElement>("sc-l-ometric").value = l.opacity_metric;
        el<HTMLInputElement>("sc-l-omin").value = String(l.opacity_metric_range[0]);
        el<HTMLInputElement>("sc-l-omax").value = String(l.opacity_metric_range[1]);
        el<HTMLInputElement>("sc-l-oa0").value = String(Math.round(l.opacity_output_range[0] * 100));
        el<HTMLInputElement>("sc-l-oa1").value = String(Math.round(l.opacity_output_range[1] * 100));
      } else {
        l.opacity_metric = null;
        el<HTMLSelectElement>("sc-l-ometric").value = "";
      }
      this.syncLayerConditionalUi(l);
      this.renderLayerInlineSims(l);
      this.renderLayersList();
      this.markDirty();
    };

    el<HTMLSelectElement>("sc-t-target").onchange = (e) =>
      onLayerFieldEdit((l) => {
        l.target_layer_id = (e.target as HTMLSelectElement).value || "__all__";
      });
    el<HTMLInputElement>("sc-t-z").oninput = (e) =>
      onLayerFieldEdit((l) => {
        l.z_index = parseInt((e.target as HTMLInputElement).value, 10) || 0;
        el<HTMLInputElement>("sc-l-z").value = String(l.z_index);
      });

    el<HTMLSelectElement>("sc-l-tmetric").onchange = (e) =>
      onLayerFieldEdit((l) => {
        const val = (e.target as HTMLSelectElement).value || null;
        if ((l.kind ?? "sprite") === "tint") {
          l.metric = val;
          l.tint_metric = null;
        } else {
          l.tint_metric = val;
        }
        this.ensureMetricAvailable(val);
        this.renderTintStopsEditor(l);
        this.renderLayerInlineSims(l);
      });
    el<HTMLSelectElement>("sc-l-tpal").onchange = (e) =>
      onLayerFieldEdit((l) => {
        const prev = l.tint_palette;
        const next = (e.target as HTMLSelectElement).value as TintPalette;
        if (next === "custom" && (!l.tint_stops || l.tint_stops.length === 0)) {
          l.tint_stops = this.getPresetStopsForRange(prev, l.tint_range);
        }
        l.tint_palette = next;
        this.syncLayerConditionalUi(l);
        this.renderTintStopsEditor(l);
        this.renderLayerInlineSims(l);
      });
    el<HTMLInputElement>("sc-l-tmin").oninput = (e) =>
      onLayerFieldEdit((l) => {
        const v = parseFloat((e.target as HTMLInputElement).value);
        if (Number.isFinite(v)) {
          l.tint_range[0] = v;
          this.updateTintPreviewBar(l);
        }
      });
    el<HTMLInputElement>("sc-l-tmax").oninput = (e) =>
      onLayerFieldEdit((l) => {
        const v = parseFloat((e.target as HTMLInputElement).value);
        if (Number.isFinite(v)) {
          l.tint_range[1] = v;
          this.updateTintPreviewBar(l);
        }
      });

    el("btn-sc-tint-to-custom").onclick = () =>
      onLayerFieldEdit((l) => {
        l.tint_stops = this.getPresetStopsForRange(l.tint_palette, l.tint_range);
        l.tint_palette = "custom";
        el<HTMLSelectElement>("sc-l-tpal").value = "custom";
        this.syncLayerConditionalUi(l);
        this.renderTintStopsEditor(l);
        this.renderLayerInlineSims(l);
      });

    el("btn-sc-add-tint-stop").onclick = () =>
      onLayerFieldEdit((l) => {
        const stops = [...(l.tint_stops ?? [])].sort((a, b) => a.value - b.value);
        const last = stops[stops.length - 1];
        const nextVal = last ? Math.round((last.value + 15) * 10) / 10 : 50;
        stops.push({
          value: nextVal,
          color: last ? "#ff3a2c" : "#36d7cf",
          strength: last ? Math.min(1, Number((last.strength + 0.15).toFixed(2))) : 0.45
        });
        l.tint_stops = stops;
        this.renderTintStopsEditor(l);
        this.updateTintPreviewBar(l);
      });

    el<HTMLSelectElement>("sc-l-ometric").onchange = (e) =>
      onLayerFieldEdit((l) => {
        l.opacity_metric = (e.target as HTMLSelectElement).value || null;
        this.ensureMetricAvailable(l.opacity_metric);
        this.syncLayerConditionalUi(l);
        this.renderLayerInlineSims(l);
      });
    el<HTMLInputElement>("sc-l-omin").oninput = (e) =>
      onLayerFieldEdit((l) => {
        l.opacity_metric_range[0] = parseFloat((e.target as HTMLInputElement).value) || 0;
      });
    el<HTMLInputElement>("sc-l-omax").oninput = (e) =>
      onLayerFieldEdit((l) => {
        l.opacity_metric_range[1] = parseFloat((e.target as HTMLInputElement).value) || 100;
      });
    el<HTMLInputElement>("sc-l-oa0").oninput = (e) =>
      onLayerFieldEdit((l) => {
        const pct = Math.min(100, Math.max(0, parseFloat((e.target as HTMLInputElement).value) || 0));
        l.opacity_output_range[0] = pct / 100;
      });
    el<HTMLInputElement>("sc-l-oa1").oninput = (e) =>
      onLayerFieldEdit((l) => {
        const pct = Math.min(100, Math.max(0, parseFloat((e.target as HTMLInputElement).value) || 100));
        l.opacity_output_range[1] = pct / 100;
      });

    // Append frames / spritesheet / cutout to flat layer (+ drag-and-drop)
    el("btn-sc-add-frame").onclick = () => el<HTMLInputElement>("sc-add-frame-input").click();
    el("btn-sc-add-sheet").onclick = () => this.openSpriteSheetModal({ kind: "append_layer" });
    el("btn-sc-add-cutout").onclick = () => el<HTMLInputElement>("sc-add-cutout-input").click();
    el<HTMLInputElement>("sc-add-frame-input").onchange = async (e) => {
      const sel = this.selectedLayer();
      const files = Array.from((e.target as HTMLInputElement).files ?? []);
      if (sel && files.length > 0) {
        const decoded = await this.decodeUploadFilesToFrames(files, 280);
        this.appendFramesToFlatLayer(sel, decoded);
      }
      (e.target as HTMLInputElement).value = "";
    };
    el<HTMLInputElement>("sc-add-cutout-input").onchange = async (e) => {
      const sel = this.selectedLayer();
      const file = (e.target as HTMLInputElement).files?.[0];
      if (sel && file) {
        const raw = await this.host.decodeFileToRgba(file);
        const res = preprocessSingleImage(raw, { ...DEFAULT_REVIVAL_OPTIONS, bgMode: "floodfill" });
        this.appendFramesToFlatLayer(sel, [{ rgba: res.trimmedPreview, ms: 400 }], t("toast.actionCutout"));
      }
      (e.target as HTMLInputElement).value = "";
    };

    const flatFramesDrop = el("sc-layer-frames");
    flatFramesDrop.ondragover = (e) => {
      e.preventDefault();
      flatFramesDrop.classList.add("dragover");
    };
    flatFramesDrop.ondragleave = () => flatFramesDrop.classList.remove("dragover");
    flatFramesDrop.ondrop = (e) => {
      e.preventDefault();
      flatFramesDrop.classList.remove("dragover");
      const sel = this.selectedLayer();
      const files = Array.from(e.dataTransfer?.files ?? []);
      if (!sel || files.length === 0) return;
      void (async () => {
        const decoded = await this.decodeUploadFilesToFrames(files, 280);
        this.appendFramesToFlatLayer(sel, decoded);
      })();
    };

    // Quick trial presets & "All Metrics" popover
    const applyScenario = (vals: Record<string, number>) => {
      for (const [k, v] of Object.entries(vals)) {
        if (this.host.simMetrics[k]) {
          this.host.simMetrics[k].value = v;
          this.host.simMetrics[k].available = true;
          this.syncMetricSliderDisplays(k);
        }
      }
      this.renderStage(0);
    };
    el("btn-sc-sim-nap").onclick = () =>
      applyScenario({ "cpu.usage": 8, "gpu.usage": 10, "mem.usage": 38, "temp.cpu": 42 });
    el("btn-sc-sim-sweat").onclick = () =>
      applyScenario({ "cpu.usage": 48, "gpu.usage": 25, "mem.usage": 84, "temp.cpu": 62 });
    el("btn-sc-sim-burn").onclick = () =>
      applyScenario({ "cpu.usage": 92, "gpu.usage": 88, "mem.usage": 91, "temp.cpu": 86 });

    el("btn-sc-all-metrics").onclick = () => {
      this.allMetricsOpen = !this.allMetricsOpen;
      el("btn-sc-all-metrics").classList.toggle("active", this.allMetricsOpen);
      el("btn-sc-all-metrics").textContent = this.allMetricsOpen ? t("sc.allMetricsOpen") : t("sc.allMetricsClosed");
      el("sc-all-metrics-pop").classList.toggle("hidden", !this.allMetricsOpen);
    };

    // Composite rules
    el("btn-sc-add-rule").onclick = () => {
      this.sceneDef.composite_rules.push({
        id: `comp_${this.sceneDef.composite_rules.length + 1}`,
        name: t("sc.compDefaultName", { n: this.sceneDef.composite_rules.length + 1 }),
        enabled: true,
        match_mode: "all",
        conditions: [{ metric: "cpu.usage", op: "gte", value: 75 }],
        show_layers: [],
        hide_layers: [],
        override_tint: null,
        trigger_alert_halo: false
      });
      this.renderCompositeRules();
      this.markDirty();
    };

    // Start Modal events
    el("btn-close-start").onclick = () => this.closeStartModal();
    document.querySelectorAll<HTMLButtonElement>("#start-size-presets button").forEach((btn) => {
      btn.onclick = () => {
        const w = btn.dataset.w || "64";
        const h = btn.dataset.h || "64";
        el<HTMLInputElement>("start-w").value = w;
        el<HTMLInputElement>("start-h").value = h;
        document.querySelectorAll<HTMLButtonElement>("#start-size-presets button").forEach((b) =>
          b.classList.toggle("active", b === btn)
        );
      };
    });
    el("btn-start-blank").onclick = () => {
      const w = parseInt(el<HTMLInputElement>("start-w").value, 10) || 64;
      const h = parseInt(el<HTMLInputElement>("start-h").value, 10) || 64;
      this.createBlankScene(w, h);
    };

    // Full config save / load (.zip or unpacked folder)
    const triggerZipOpen = () => el<HTMLInputElement>("sc-import-zip-input").click();
    const triggerDirOpen = () => el<HTMLInputElement>("sc-import-dir-input").click();
    el("btn-load-scene-zip").onclick = triggerZipOpen;
    el("btn-save-scene-zip").onclick = () => this.saveProjectZip();
    el("btn-sc-empty-open-zip").onclick = triggerZipOpen;
    el("btn-start-open-zip").onclick = triggerZipOpen;
    el("btn-start-open-dir").onclick = triggerDirOpen;

    el<HTMLInputElement>("sc-import-zip-input").onchange = async (e) => {
      const file = (e.target as HTMLInputElement).files?.[0];
      if (file) await this.loadConfigFromZipFile(file);
      (e.target as HTMLInputElement).value = "";
    };
    el<HTMLInputElement>("sc-import-dir-input").onchange = async (e) => {
      const files = Array.from((e.target as HTMLInputElement).files ?? []);
      if (files.length > 0) await this.loadConfigFromDirectoryFiles(files);
      (e.target as HTMLInputElement).value = "";
    };

    // Built-in Assets Modal events
    el("btn-close-builtin").onclick = () => this.closeBuiltinAssetsModal();
    document.querySelectorAll<HTMLButtonElement>("#sc-asset-cats button").forEach((btn) => {
      btn.onclick = () => {
        this.activeAssetCategory = (btn.dataset.cat as AssetCategory) || "all";
        document.querySelectorAll<HTMLButtonElement>("#sc-asset-cats button").forEach((b) =>
          b.classList.toggle("active", b === btn)
        );
        this.renderBuiltinAssets();
      };
    });

    // SpriteSheet Modal events
    el("btn-close-ss").onclick = () => this.closeSpriteSheetModal();
    el("btn-ss-pick-file").onclick = () => el<HTMLInputElement>("ss-file-input").click();
    el("btn-ss-repick").onclick = () => el<HTMLInputElement>("ss-file-input").click();
    el<HTMLInputElement>("ss-file-input").onchange = async (e) => {
      const file = (e.target as HTMLInputElement).files?.[0];
      if (file) await this.loadSpriteSheetFile(file);
      (e.target as HTMLInputElement).value = "";
    };

    const ssEmptyDrop = el("ss-empty-picker");
    ssEmptyDrop.ondragover = (e) => {
      e.preventDefault();
      ssEmptyDrop.classList.add("dragover");
    };
    ssEmptyDrop.ondragleave = () => ssEmptyDrop.classList.remove("dragover");
    ssEmptyDrop.ondrop = (e) => {
      e.preventDefault();
      ssEmptyDrop.classList.remove("dragover");
      const file = e.dataTransfer?.files?.[0];
      if (file) void this.loadSpriteSheetFile(file);
    };

    const ssGridWrap = el("ss-grid-wrap");
    ssGridWrap.ondragover = (e) => {
      e.preventDefault();
      ssGridWrap.classList.add("dragover");
    };
    ssGridWrap.ondragleave = () => ssGridWrap.classList.remove("dragover");
    ssGridWrap.ondrop = (e) => {
      e.preventDefault();
      ssGridWrap.classList.remove("dragover");
      const file = e.dataTransfer?.files?.[0];
      if (file) void this.loadSpriteSheetFile(file);
    };

    el<HTMLInputElement>("ss-cols").oninput = (e) => {
      this.ssCols = Math.min(32, Math.max(1, parseInt((e.target as HTMLInputElement).value, 10) || 1));
      this.recomputeSpriteSheetGrid(true);
    };
    el<HTMLInputElement>("ss-rows").oninput = (e) => {
      this.ssRows = Math.min(32, Math.max(1, parseInt((e.target as HTMLInputElement).value, 10) || 1));
      this.recomputeSpriteSheetGrid(true);
    };
    el<HTMLInputElement>("ss-fps").oninput = (e) => {
      this.ssFps = Math.min(15, Math.max(0.5, parseFloat((e.target as HTMLInputElement).value) || 5));
      this.rebuildSpriteSheetPreview();
    };
    el<HTMLInputElement>("ss-crop-union").onchange = (e) => {
      this.ssCropUnion = (e.target as HTMLInputElement).checked;
      this.rebuildSpriteSheetPreview();
    };

    el("btn-ss-select-nonempty").onclick = () => {
      this.ssSelected = this.ssNonEmpty.map((ok, i) => (ok ? i : -1)).filter((i) => i >= 0);
      this.renderSpriteSheetGrid();
      this.rebuildSpriteSheetPreview();
    };
    el("btn-ss-select-all").onclick = () => {
      this.ssSelected = this.ssNonEmpty.map((_, i) => i);
      this.renderSpriteSheetGrid();
      this.rebuildSpriteSheetPreview();
    };
    el("btn-ss-clear").onclick = () => {
      this.ssSelected = [];
      this.renderSpriteSheetGrid();
      this.rebuildSpriteSheetPreview();
    };

    const ssGridCvs = el<HTMLCanvasElement>("ss-grid-canvas");
    ssGridCvs.onclick = (e) => {
      if (!this.ssSourceImg) return;
      const rect = ssGridCvs.getBoundingClientRect();
      const scaleX = ssGridCvs.width > 0 ? rect.width / ssGridCvs.width : 1;
      const scaleY = ssGridCvs.height > 0 ? rect.height / ssGridCvs.height : 1;
      const px = (e.clientX - rect.left) / (this.ssGridScale * scaleX);
      const py = (e.clientY - rect.top) / (this.ssGridScale * scaleY);
      const col = Math.min(this.ssCols - 1, Math.max(0, Math.floor(px / this.ssCellW)));
      const row = Math.min(this.ssRows - 1, Math.max(0, Math.floor(py / this.ssCellH)));
      const idx = row * this.ssCols + col;

      if (e.shiftKey && this.ssLastClickedIdx !== null) {
        const lo = Math.min(this.ssLastClickedIdx, idx);
        const hi = Math.max(this.ssLastClickedIdx, idx);
        for (let k = lo; k <= hi; k++) {
          if (this.ssNonEmpty[k] && !this.ssSelected.includes(k)) {
            this.ssSelected.push(k);
          }
        }
      } else {
        const pos = this.ssSelected.indexOf(idx);
        if (pos >= 0) {
          this.ssSelected.splice(pos, 1);
        } else {
          this.ssSelected.push(idx);
        }
      }
      this.ssLastClickedIdx = idx;
      this.renderSpriteSheetGrid();
      this.rebuildSpriteSheetPreview();
    };

    el("btn-ss-confirm").onclick = () => this.confirmSpriteSheetImport();

    // Export Modal events
    el("btn-close-export").onclick = () => this.closeExportModal();
    el<HTMLInputElement>("sc-meta-id").oninput = (e) => {
      this.host.packMeta.id = (e.target as HTMLInputElement).value;
      el<HTMLInputElement>("meta-id").value = this.host.packMeta.id;
      this.markDirty();
    };
    el<HTMLInputElement>("sc-meta-name").oninput = (e) => {
      this.host.packMeta.name = (e.target as HTMLInputElement).value;
      el<HTMLInputElement>("meta-name").value = this.host.packMeta.name;
      this.markDirty();
    };
    el<HTMLInputElement>("sc-meta-author").oninput = (e) => {
      this.host.packMeta.author = (e.target as HTMLInputElement).value;
      el<HTMLInputElement>("meta-author").value = this.host.packMeta.author;
      this.markDirty();
    };
    el("btn-sc-export-zip").onclick = () => this.exportZip();
    el("btn-sc-export-dir").onclick = () => void this.exportDir();

    // Backdrop click & Escape to close any open modal
    (["modal-start", "modal-builtin-assets", "modal-export", "modal-spritesheet"] as const).forEach((id) => {
      const modal = el(id);
      modal.addEventListener("click", (e) => {
        if (e.target === modal) modal.classList.add("hidden");
      });
    });
    window.addEventListener("keydown", (e) => {
      if (e.key === "Escape") {
        this.closeStartModal();
        this.closeBuiltinAssetsModal();
        this.closeExportModal();
        this.closeSpriteSheetModal();
      }
    });
  }

  public saveProjectZip(): void {
    if (this.sceneDef.layers.length === 0) {
      this.host.showToast(t("toast.saveEmptyBlocked"));
      return;
    }
    const built = this.getBuiltPack();
    const safeId = this.host.packMeta.id.trim().replace(/[^a-zA-Z0-9_-]/g, "_") || "custom_sprite_v2";
    triggerZipDownload(safeId, built.zipBytes);
    const hasEmptyLayer = this.sceneDef.layers.some(
      (l) => (l.kind ?? "sprite") !== "tint" && l.frames.length === 0
    );
    const kb = (built.zipBytes.length / 1024).toFixed(1);
    this.host.showToast(
      hasEmptyLayer
        ? t("toast.savedWithEmptyLayer", { id: safeId, kb })
        : t("toast.savedPack", { id: safeId, kb })
    );
  }

  private applyImportedPack(
    imported: Awaited<ReturnType<typeof importPackV2Zip>>,
    sourceLabel: string
  ): void {
    this.host.onApplyLoadedPack(imported.meta, imported.bindingProfile);
    this.selectedTemplateId = "imported";
    this.sceneDef = imported.sceneDef;
    this.layerFrames = imported.layerFrames;
    this.flatFramesBackup.clear();
    this.selectedLayerId = this.sceneDef.layers[0]?.id ?? "";
    this.selectedStageIdx = 0;
    this.inspectorTab = "layer";
    this.syncInspectorTabs();
    this.engine.reset();
    this.dirty = true;
    this.lastBuild = null;
    this.closeStartModal();
    this.renderAll();

    const totalFrames = Array.from(this.layerFrames.values()).reduce((sum, list) => sum + list.length, 0);
    const note = imported.importedFromClassicTray ? t("toast.loadedClassicNote") : "";
    this.host.showToast(
      t("toast.loadedConfig", {
        name: imported.meta.name,
        note,
        layers: this.sceneDef.layers.length,
        frames: totalFrames,
        source: sourceLabel
      })
    );
  }

  public async loadConfigFromZipFile(file: File): Promise<void> {
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      const imported = await importPackV2Zip(bytes, this.host.decodePngBytes);
      this.applyImportedPack(imported, file.name);
    } catch (err) {
      const raw = err instanceof Error ? err.message : String(err);
      this.host.showToast(t("toast.loadConfigFailed", { err: localizeErrorMessage(raw) }));
    }
  }

  public async loadConfigFromDirectoryFiles(files: File[]): Promise<void> {
    try {
      const fileMap = new Map<string, Uint8Array>();
      for (const f of files) {
        const rel = (f as File & { webkitRelativePath?: string }).webkitRelativePath || f.name;
        fileMap.set(rel, new Uint8Array(await f.arrayBuffer()));
      }
      const imported = await importPackFromFileMap(fileMap, this.host.decodePngBytes);
      this.applyImportedPack(imported, t("toast.dirSourceLabel"));
    } catch (err) {
      const raw = err instanceof Error ? err.message : String(err);
      this.host.showToast(t("toast.loadDirFailed", { err: localizeErrorMessage(raw) }));
    }
  }

  public exportZip(): void {
    const reason = this.getExportBlockReason();
    if (reason) {
      this.host.showToast(reason);
      return;
    }
    const built = this.getBuiltPack();
    const safeId = this.host.packMeta.id.trim().replace(/[^a-zA-Z0-9_-]/g, "_") || "custom_sprite_v2";
    triggerZipDownload(safeId, built.zipBytes);
    this.host.showToast(t("toast.exportedSceneZip", { id: safeId, kb: (built.zipBytes.length / 1024).toFixed(1) }));
  }

  public async exportDir(): Promise<void> {
    const reason = this.getExportBlockReason();
    if (reason) {
      this.host.showToast(reason);
      return;
    }
    try {
      const built = this.getBuiltPack();
      const count = await exportPackToDirectory(built.files);
      this.host.showToast(t("toast.exportedSceneDir", { count }));
    } catch (err) {
      const raw = err instanceof Error ? err.message : String(err);
      this.host.showToast(localizeErrorMessage(raw));
    }
  }
}
