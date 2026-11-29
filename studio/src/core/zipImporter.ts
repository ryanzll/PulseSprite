import { upgradeLegacyEmbeddedTints, type SceneDef, type SceneLayerDef } from "./sceneTypes.ts";
import type { BindingProfile, FrameDef, RgbaBuffer } from "./types.ts";
import type { PackMeta } from "./zipExporter.ts";

export interface ImportedPackResult {
  meta: PackMeta;
  sceneDef: SceneDef;
  layerFrames: Map<string, { rgba: RgbaBuffer; ms: number }[]>;
  bindingProfile?: BindingProfile;
  importedFromClassicTray: boolean;
}

function readU16LE(buf: Uint8Array, off: number): number {
  return buf[off] | (buf[off + 1] << 8);
}

function readU32LE(buf: Uint8Array, off: number): number {
  return (buf[off] | (buf[off + 1] << 8) | (buf[off + 2] << 16) | (buf[off + 3] << 24)) >>> 0;
}

async function inflateRawDeflate(compressed: Uint8Array): Promise<Uint8Array> {
  if (typeof DecompressionStream === "undefined") {
    throw new Error("当前运行环境不支持 Deflate ZIP 解压，请使用现代浏览器或 Stored ZIP。");
  }
  const copy = new Uint8Array(compressed);
  const stream = new Blob([copy]).stream().pipeThrough(new DecompressionStream("deflate-raw"));
  const ab = await new Response(stream).arrayBuffer();
  return new Uint8Array(ab);
}

export async function parseZipEntries(bytes: Uint8Array): Promise<Map<string, Uint8Array>> {
  if (bytes.length < 22) {
    throw new Error("无效的 .zip 文件（文件过小）");
  }

  // Locate End of Central Directory (PK\x05\x06) scanning backward
  const minOff = Math.max(0, bytes.length - 65557);
  let eocdOff = -1;
  for (let i = bytes.length - 22; i >= minOff; i--) {
    if (bytes[i] === 0x50 && bytes[i + 1] === 0x4b && bytes[i + 2] === 0x05 && bytes[i + 3] === 0x06) {
      eocdOff = i;
      break;
    }
  }
  if (eocdOff < 0) {
    throw new Error("无效的 .zip 文件（未找到中央目录结束标记 EOCD）");
  }

  const totalEntries = readU16LE(bytes, eocdOff + 10);
  const cdOffset = readU32LE(bytes, eocdOff + 16);
  const decoder = new TextDecoder("utf-8");
  const entries = new Map<string, Uint8Array>();

  let pos = cdOffset;
  for (let idx = 0; idx < totalEntries; idx++) {
    if (pos + 46 > bytes.length || readU32LE(bytes, pos) !== 0x02014b50) {
      throw new Error("无效的 .zip 中央目录记录");
    }
    const method = readU16LE(bytes, pos + 10);
    const compSize = readU32LE(bytes, pos + 20);
    const nameLen = readU16LE(bytes, pos + 28);
    const extraLen = readU16LE(bytes, pos + 30);
    const commentLen = readU16LE(bytes, pos + 32);
    const localHdrOff = readU32LE(bytes, pos + 42);

    const rawName = decoder.decode(bytes.subarray(pos + 46, pos + 46 + nameLen));
    pos += 46 + nameLen + extraLen + commentLen;

    const cleanName = rawName.replace(/\\/g, "/");
    if (!cleanName || cleanName.endsWith("/")) continue;
    if (cleanName.startsWith("/") || cleanName.includes("..")) {
      throw new Error(`检测到不安全的压缩包路径: ${cleanName}`);
    }

    if (localHdrOff + 30 > bytes.length || readU32LE(bytes, localHdrOff) !== 0x04034b50) {
      throw new Error(`无效的本地文件头: ${cleanName}`);
    }
    const lNameLen = readU16LE(bytes, localHdrOff + 26);
    const lExtraLen = readU16LE(bytes, localHdrOff + 28);
    const dataStart = localHdrOff + 30 + lNameLen + lExtraLen;
    const dataEnd = dataStart + compSize;
    if (dataEnd > bytes.length) {
      throw new Error(`压缩包条目越界: ${cleanName}`);
    }

    const slice = bytes.subarray(dataStart, dataEnd);
    if (method === 0) {
      entries.set(cleanName, new Uint8Array(slice));
    } else if (method === 8) {
      entries.set(cleanName, await inflateRawDeflate(slice));
    } else {
      throw new Error(`不支持的 ZIP 压缩方式 (${method}): ${cleanName}`);
    }
  }

  return entries;
}

function normalizeSceneLayer(raw: Partial<SceneLayerDef>, idx: number): SceneLayerDef {
  return {
    id: raw.id ?? `layer_${idx + 1}`,
    name: raw.name ?? `图层 ${idx + 1}`,
    kind: raw.kind === "tint" ? "tint" : "sprite",
    target_layer_id: raw.target_layer_id ?? null,
    enabled: raw.enabled ?? true,
    x: raw.x ?? 0,
    y: raw.y ?? 0,
    scale: raw.scale ?? 1,
    z_index: raw.z_index ?? idx,
    opacity: raw.opacity ?? 1,
    frames: Array.isArray(raw.frames) ? raw.frames : [],
    metric: raw.metric ?? null,
    fallback: raw.fallback ?? null,
    playback: raw.playback ?? "loop",
    speed_range: raw.speed_range ?? [0.6, 3.0],
    fps_range:
      Array.isArray(raw.fps_range) && raw.fps_range.length === 2
        ? [Number(raw.fps_range[0]) || 0.5, Number(raw.fps_range[1]) || 3.0]
        : null,
    level_range: raw.level_range ?? [0, 100],
    visible_gte: raw.visible_gte ?? null,
    visible_lte: raw.visible_lte ?? null,
    only_when_composite: raw.only_when_composite ?? false,
    tint_metric: raw.tint_metric ?? null,
    tint_palette: raw.tint_palette ?? "none",
    tint_range: raw.tint_range ?? [45, 85],
    tint_stops: Array.isArray(raw.tint_stops) ? raw.tint_stops : [],
    stages: Array.isArray(raw.stages) ? raw.stages : [],
    opacity_metric: raw.opacity_metric ?? null,
    opacity_metric_range: raw.opacity_metric_range ?? [0, 100],
    opacity_output_range: raw.opacity_output_range ?? [0.2, 1.0]
  };
}

function normalizeBindingProfile(raw?: BindingProfile): BindingProfile | undefined {
  if (!raw) return undefined;
  const fg = raw.tray_bindings?.fill_gauge;
  return {
    ...raw,
    tray_mode: raw.tray_mode === "PINNED" ? "PINNED" : "AUTO_PARALLEL",
    pinned_fill_level: raw.pinned_fill_level ?? 4,
    tray_bindings: {
      ...raw.tray_bindings,
      fill_gauge: fg ?? {
        style: "backdrop",
        metric: "mem.usage",
        fallback: null,
        color: "#36d7cf",
        range: [0, 100]
      }
    },
    alerts: [],
    tray_rotation_slots: []
  };
}

function normalizeFrameDef(f: FrameDef | string): { file: string; ms: number } {
  if (typeof f === "string") return { file: f, ms: 300 };
  return { file: f.file, ms: Math.max(80, Math.round(f.ms ?? 300)) };
}

export async function importPackFromFileMap(
  rawFiles: Map<string, Uint8Array>,
  decodePng: (bytes: Uint8Array) => Promise<RgbaBuffer>
): Promise<ImportedPackResult> {
  // Normalize paths and locate manifest.json (either at root or inside a single top-level directory)
  const files = new Map<string, Uint8Array>();
  for (const [k, v] of rawFiles.entries()) {
    files.set(k.replace(/\\/g, "/").replace(/^\/+/, ""), v);
  }

  let manifestKey: string | null = null;
  if (files.has("manifest.json")) {
    manifestKey = "manifest.json";
  } else {
    for (const k of files.keys()) {
      const parts = k.split("/");
      if (parts.length === 2 && parts[1] === "manifest.json") {
        manifestKey = k;
        break;
      }
    }
  }
  if (!manifestKey) {
    throw new Error("未找到 manifest.json（请确认选择的是 PulseSprite 角色包 .zip 或包含 manifest.json 的目录）");
  }

  const prefix = manifestKey === "manifest.json" ? "" : manifestKey.slice(0, -"manifest.json".length);
  const lookupFile = (rel: string): Uint8Array | undefined => {
    const cleanRel = rel.replace(/\\/g, "/").replace(/^\/+/, "");
    return files.get(prefix + cleanRel) ?? files.get(cleanRel);
  };

  const manifestText = new TextDecoder("utf-8").decode(files.get(manifestKey)!);
  const manifest = JSON.parse(manifestText) as {
    schema_version?: number;
    id?: string;
    name?: string;
    author?: string;
    tray?: {
      macos_template?: boolean;
      states?: Record<string, { frames?: (FrameDef | string)[]; default_fps?: number }>;
    };
    states?: Record<string, { frames?: (FrameDef | string)[]; default_fps?: number }>;
    scene?: Partial<SceneDef>;
    default_bindings?: BindingProfile;
  };

  const meta: PackMeta = {
    id: manifest.id || "custom_sprite_v2",
    name: manifest.name || "导入场景包",
    author: manifest.author || "PulseSprite Studio",
    macosTemplate: Boolean(manifest.tray?.macos_template)
  };

  if (manifest.scene && Array.isArray(manifest.scene.layers)) {
    const sceneDef: SceneDef = {
      width: Math.min(256, Math.max(32, Math.round(manifest.scene.width ?? 64))),
      height: Math.min(256, Math.max(32, Math.round(manifest.scene.height ?? 64))),
      layers: upgradeLegacyEmbeddedTints(
        manifest.scene.layers.map((l, idx) => normalizeSceneLayer(l, idx))
      ),
      composite_rules: Array.isArray(manifest.scene.composite_rules) ? manifest.scene.composite_rules : []
    };

    const layerFrames = new Map<string, { rgba: RgbaBuffer; ms: number }[]>();
    for (const layer of sceneDef.layers) {
      if ((layer.kind ?? "sprite") === "tint") {
        layer.frames = [];
        layerFrames.set(layer.id, []);
        continue;
      }
      const decodedList: { rgba: RgbaBuffer; ms: number }[] = [];
      for (const fRaw of layer.frames) {
        const fd = normalizeFrameDef(fRaw);
        const pngBytes = lookupFile(`scene/layers/${layer.id}/${fd.file}`);
        if (!pngBytes) {
          throw new Error(`图层「${layer.name}」缺少帧图片：scene/layers/${layer.id}/${fd.file}`);
        }
        const rgba = await decodePng(pngBytes);
        decodedList.push({ rgba, ms: fd.ms });
      }
      layer.frames = decodedList.map((d, i) => ({
        file: `frame_${String(i + 1).padStart(2, "0")}.png`,
        ms: d.ms
      }));
      layerFrames.set(layer.id, decodedList);
    }

    return {
      meta,
      sceneDef,
      layerFrames,
      bindingProfile: normalizeBindingProfile(manifest.default_bindings),
      importedFromClassicTray: false
    };
  }

  // Fallback for classic tray-only packs (no scene section): import calm/idle frames onto a 64x64 hero layer
  const statesObj = manifest.tray?.states ?? manifest.states ?? {};
  const firstStateKey = ["calm", "idle", "active", "busy"].find((k) => statesObj[k]?.frames?.length) ??
    Object.keys(statesObj).find((k) => statesObj[k]?.frames?.length);
  const heroFrames: { rgba: RgbaBuffer; ms: number }[] = [];

  if (firstStateKey && statesObj[firstStateKey]?.frames) {
    const defaultMs = statesObj[firstStateKey]?.default_fps
      ? Math.max(80, Math.round(1000 / Math.max(0.5, statesObj[firstStateKey].default_fps!)))
      : 350;
    for (const fRaw of statesObj[firstStateKey].frames!) {
      const fd = typeof fRaw === "string" ? { file: fRaw, ms: defaultMs } : normalizeFrameDef(fRaw);
      const pngBytes =
        lookupFile(`tray/32/base/${fd.file}`) ??
        lookupFile(`32/base/${fd.file}`) ??
        lookupFile(`tray/16/base/${fd.file}`) ??
        lookupFile(`16/base/${fd.file}`);
      if (pngBytes) {
        heroFrames.push({ rgba: await decodePng(pngBytes), ms: fd.ms });
      }
    }
  }

  const w0 = heroFrames[0]?.rgba.width ?? 32;
  const h0 = heroFrames[0]?.rgba.height ?? 32;
  const sceneDef: SceneDef = {
    width: 64,
    height: 64,
    layers: [
      normalizeSceneLayer(
        {
          id: "hero",
          name: meta.name || "主角",
          x: Math.max(0, Math.floor((64 - w0) / 2)),
          y: Math.max(0, Math.floor((64 - h0) / 2)),
          metric: "cpu.usage",
          playback: "speed",
          frames: heroFrames.map((f, i) => ({
            file: `frame_${String(i + 1).padStart(2, "0")}.png`,
            ms: f.ms
          }))
        },
        0
      )
    ],
    composite_rules: []
  };

  return {
    meta,
    sceneDef,
    layerFrames: new Map([["hero", heroFrames]]),
    bindingProfile: normalizeBindingProfile(manifest.default_bindings),
    importedFromClassicTray: true
  };
}

export async function importPackV2Zip(
  zipBytes: Uint8Array,
  decodePng: (bytes: Uint8Array) => Promise<RgbaBuffer>
): Promise<ImportedPackResult> {
  const entries = await parseZipEntries(zipBytes);
  return importPackFromFileMap(entries, decodePng);
}
