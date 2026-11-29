import { BUILTIN_PROP_CATALOG } from "./builtinProps.ts";
import { crc32, encodeRgbaPng } from "./pngEncoder.ts";
import type { SceneDef } from "./sceneTypes.ts";
import type {
  BakedTrayStates,
  BindingProfile,
  PackManifestV2,
  PropDef,
  RgbaBuffer,
  StateDef,
  TrayStateName
} from "./types.ts";
import { TRAY_STATES } from "./types.ts";

export interface SceneExportBundle {
  def: SceneDef;
  layerFrames: Map<string, { rgba: RgbaBuffer; ms: number }[]>;
}

export interface PackMeta {
  id: string;
  name: string;
  author: string;
  macosTemplate: boolean;
}

export interface BuiltPackV2Result {
  manifestJson: string;
  files: Map<string, Uint8Array>;
  zipBytes: Uint8Array;
}

function writeU16LE(buf: Uint8Array, off: number, val: number): void {
  buf[off] = val & 0xff;
  buf[off + 1] = (val >>> 8) & 0xff;
}

function writeU32LE(buf: Uint8Array, off: number, val: number): void {
  buf[off] = val & 0xff;
  buf[off + 1] = (val >>> 8) & 0xff;
  buf[off + 2] = (val >>> 16) & 0xff;
  buf[off + 3] = (val >>> 24) & 0xff;
}

export function buildStoredZip(entries: Map<string, Uint8Array>): Uint8Array {
  const encoder = new TextEncoder();
  const localParts: Uint8Array[] = [];
  const cdParts: Uint8Array[] = [];
  let localOffset = 0;

  for (const [name, data] of entries.entries()) {
    const nameBytes = encoder.encode(name);
    const sum = crc32(data);

    const localHdr = new Uint8Array(30 + nameBytes.length);
    writeU32LE(localHdr, 0, 0x04034b50);
    writeU16LE(localHdr, 4, 20);
    writeU16LE(localHdr, 6, 0x0800); // UTF-8 filename flag
    writeU16LE(localHdr, 8, 0); // Stored (method 0)
    writeU16LE(localHdr, 10, 0);
    writeU16LE(localHdr, 12, 0);
    writeU32LE(localHdr, 14, sum);
    writeU32LE(localHdr, 18, data.length);
    writeU32LE(localHdr, 22, data.length);
    writeU16LE(localHdr, 26, nameBytes.length);
    writeU16LE(localHdr, 28, 0);
    localHdr.set(nameBytes, 30);

    const cdHdr = new Uint8Array(46 + nameBytes.length);
    writeU32LE(cdHdr, 0, 0x02014b50);
    writeU16LE(cdHdr, 4, 20);
    writeU16LE(cdHdr, 6, 20);
    writeU16LE(cdHdr, 8, 0x0800);
    writeU16LE(cdHdr, 10, 0);
    writeU16LE(cdHdr, 12, 0);
    writeU16LE(cdHdr, 14, 0);
    writeU32LE(cdHdr, 16, sum);
    writeU32LE(cdHdr, 20, data.length);
    writeU32LE(cdHdr, 24, data.length);
    writeU16LE(cdHdr, 28, nameBytes.length);
    writeU16LE(cdHdr, 30, 0);
    writeU16LE(cdHdr, 32, 0);
    writeU16LE(cdHdr, 34, 0);
    writeU16LE(cdHdr, 36, 0);
    writeU32LE(cdHdr, 38, 0);
    writeU32LE(cdHdr, 42, localOffset);
    cdHdr.set(nameBytes, 46);

    localParts.push(localHdr, data);
    cdParts.push(cdHdr);
    localOffset += localHdr.length + data.length;
  }

  const cdSize = cdParts.reduce((a, b) => a + b.length, 0);
  const eocd = new Uint8Array(22);
  writeU32LE(eocd, 0, 0x06054b50);
  writeU16LE(eocd, 4, 0);
  writeU16LE(eocd, 6, 0);
  writeU16LE(eocd, 8, entries.size);
  writeU16LE(eocd, 10, entries.size);
  writeU32LE(eocd, 12, cdSize);
  writeU32LE(eocd, 16, localOffset);
  writeU16LE(eocd, 20, 0);

  const totalLen = localOffset + cdSize + eocd.length;
  const zip = new Uint8Array(totalLen);
  let pos = 0;
  for (const part of localParts) {
    zip.set(part, pos);
    pos += part.length;
  }
  for (const part of cdParts) {
    zip.set(part, pos);
    pos += part.length;
  }
  zip.set(eocd, pos);
  return zip;
}

export function buildPackV2Zip(
  meta: PackMeta,
  bakedStates: BakedTrayStates,
  bindings: BindingProfile,
  sceneBundle?: SceneExportBundle
): BuiltPackV2Result {
  const safeId = meta.id.trim().replace(/[^a-zA-Z0-9_-]/g, "_") || "custom_sprite_v2";
  const states: Record<string, StateDef> = {};
  const files = new Map<string, Uint8Array>();

  for (const stateName of TRAY_STATES) {
    const frames = bakedStates[stateName as TrayStateName];
    const defs = frames.map((f, idx) => {
      const num = String(idx + 1).padStart(2, "0");
      const fname = `${stateName}_${num}.png`;
      files.set(`${safeId}/tray/16/base/${fname}`, encodeRgbaPng(f.img16));
      files.set(`${safeId}/tray/24/base/${fname}`, encodeRgbaPng(f.img24));
      files.set(`${safeId}/tray/32/base/${fname}`, encodeRgbaPng(f.img32));
      return { file: fname, ms: f.ms };
    });
    states[stateName] = { frames: defs };
  }

  let normalizedScene: SceneDef | undefined;
  if (sceneBundle) {
    normalizedScene = JSON.parse(JSON.stringify(sceneBundle.def)) as SceneDef;
    for (const layer of normalizedScene.layers) {
      if ((layer.kind ?? "sprite") === "tint") {
        layer.frames = [];
        continue;
      }
      const frames = sceneBundle.layerFrames.get(layer.id) ?? [];
      layer.frames = frames.map((f, idx) => {
        const fname = `frame_${String(idx + 1).padStart(2, "0")}.png`;
        files.set(`${safeId}/scene/layers/${layer.id}/${fname}`, encodeRgbaPng(f.rgba));
        return { file: fname, ms: Math.max(80, Math.round(f.ms)) };
      });
    }
  }

  const props: Record<string, PropDef> = {};
  for (const b of BUILTIN_PROP_CATALOG) {
    const shortName = b.id.replace("builtin:", "");
    props[shortName] = { source: b.id, driver: b.defaultDriver };
  }

  const manifest: PackManifestV2 = {
    schema_version: 2,
    id: safeId,
    name: meta.name.trim() || "自定义PulseSprite角色包",
    author: meta.author.trim() || "PulseSprite Studio User",
    capabilities: {
      has_tray: true,
      has_pet: Boolean(normalizedScene)
    },
    tray: {
      sizes: [16, 24, 32],
      macos_template: meta.macosTemplate,
      states,
      props
    },
    ...(normalizedScene ? { scene: normalizedScene } : {}),
    default_bindings: bindings
  };

  const manifestJson = JSON.stringify(manifest, null, 2);
  files.set(`${safeId}/manifest.json`, new TextEncoder().encode(manifestJson));

  return {
    manifestJson,
    files,
    zipBytes: buildStoredZip(files)
  };
}

export function triggerZipDownload(packId: string, zipBytes: Uint8Array): void {
  const copy = new Uint8Array(zipBytes);
  const blob = new Blob([copy], { type: "application/zip" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = `${packId}.zip`;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export async function exportPackToDirectory(files: Map<string, Uint8Array>): Promise<number> {
  const picker = (window as unknown as {
    showDirectoryPicker?: (opts?: { mode?: string }) => Promise<FileSystemDirectoryHandle>;
  }).showDirectoryPicker;
  if (!picker) {
    throw new Error("当前浏览器不支持 File System Access API，请使用“.zip 导出”。");
  }
  const rootHandle = await picker({ mode: "readwrite" });
  let count = 0;

  for (const [relPath, bytes] of files.entries()) {
    const segs = relPath.split("/").filter(Boolean);
    const fname = segs.pop();
    if (!fname) continue;

    let dir = rootHandle;
    for (const seg of segs) {
      dir = await dir.getDirectoryHandle(seg, { create: true });
    }
    const fileHandle = await dir.getFileHandle(fname, { create: true });
    const writable = await fileHandle.createWritable();
    const copy = new Uint8Array(bytes);
    await writable.write(copy);
    await writable.close();
    count++;
  }
  return count;
}
