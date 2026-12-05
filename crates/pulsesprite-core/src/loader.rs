use crate::compositor::{decode_rgba8_png, LazyTrayCache, RgbaImage};
use crate::manifest::{parse_manifest_json, PackManifestV2};
use crate::scene::AnimationDef;
use crate::tray_scene::TrayLayerDef;
use crate::frame_sizes::SizedFrameCache;
use crate::scene::LoadedScene;
use crate::tray_scene::{ComposerLayerInput, LoadedTray, TrayComposer};
use flate2::read::DeflateDecoder;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PackSummary {
    pub id: String,
    pub name: String,
    pub author: String,
    pub schema_version: u32,
    pub source_kind: String, // "folder" or "zip"
    pub path: PathBuf,
    pub has_pet: bool,
    #[serde(default)]
    pub has_scene: bool,
    /// The pack defines tray layers (otherwise the tray shows the app icon).
    #[serde(default)]
    pub has_tray_layers: bool,
}

pub struct LoadedPackV2 {
    pub manifest: PackManifestV2,
    pub pack_path: PathBuf,
    pub source_kind: String,
    pub loaded_raw_frames: usize,
    pub is_fallback: bool,
    pub cache: LazyTrayCache,
    pub pet_cache: LazyTrayCache,
    pub scene: Option<LoadedScene>,
    /// Animated tray layers, composited into the tray icon. `None` when the pack defines no tray
    /// layers; the tray then shows the app icon (`cache` holds that single static frame).
    pub tray: Option<LoadedTray>,
}

trait PackFileSource {
    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>, String>;
}

struct FolderSource {
    root: PathBuf,
}

impl PackFileSource for FolderSource {
    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>, String> {
        let joined = rel_path.split('/').fold(self.root.clone(), |acc, seg| acc.join(seg));
        fs::read(&joined).map_err(|e| format!("read {} failed: {e}", joined.display()))
    }
}

struct ZipSource {
    files: HashMap<String, Vec<u8>>,
}

impl PackFileSource for ZipSource {
    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>, String> {
        self.files
            .get(rel_path)
            .cloned()
            .ok_or_else(|| format!("entry '{rel_path}' missing in zip archive"))
    }
}

fn read_u16_le(data: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([data[off], data[off + 1]])
}

fn read_u32_le(data: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
}

/// Pure-Rust ZIP reader supporting Stored (0) and Deflate (8) entries with CRC32 validation.
pub fn extract_zip_entries(zip_bytes: &[u8]) -> Result<HashMap<String, Vec<u8>>, String> {
    if zip_bytes.len() < 22 {
        return Err("zip file too small".to_string());
    }
    let min_eocd = zip_bytes.len().saturating_sub(22 + 65_535);
    let mut eocd_pos = None;
    for i in (min_eocd..=zip_bytes.len() - 22).rev() {
        if &zip_bytes[i..i + 4] == b"PK\x05\x06" {
            eocd_pos = Some(i);
            break;
        }
    }
    let eocd = eocd_pos.ok_or_else(|| "zip EOCD signature not found".to_string())?;
    let total_entries = read_u16_le(zip_bytes, eocd + 10) as usize;
    let cd_size = read_u32_le(zip_bytes, eocd + 12) as usize;
    let cd_offset = read_u32_le(zip_bytes, eocd + 16) as usize;

    if cd_offset + cd_size > zip_bytes.len() {
        return Err("zip central directory out of bounds".to_string());
    }

    let mut raw_entries: Vec<(String, Vec<u8>)> = Vec::with_capacity(total_entries);
    let mut cursor = cd_offset;

    for _ in 0..total_entries {
        if cursor + 46 > zip_bytes.len() || &zip_bytes[cursor..cursor + 4] != b"PK\x01\x02" {
            return Err("invalid zip central directory header".to_string());
        }
        let method = read_u16_le(zip_bytes, cursor + 10);
        let expected_crc = read_u32_le(zip_bytes, cursor + 16);
        let comp_size = read_u32_le(zip_bytes, cursor + 20) as usize;
        let uncomp_size = read_u32_le(zip_bytes, cursor + 24) as usize;
        let fname_len = read_u16_le(zip_bytes, cursor + 28) as usize;
        let extra_len = read_u16_le(zip_bytes, cursor + 30) as usize;
        let comment_len = read_u16_le(zip_bytes, cursor + 32) as usize;
        let local_offset = read_u32_le(zip_bytes, cursor + 42) as usize;

        let name_end = cursor + 46 + fname_len;
        if name_end > zip_bytes.len() {
            return Err("zip central entry filename truncated".to_string());
        }
        let raw_name = String::from_utf8_lossy(&zip_bytes[cursor + 46..name_end])
            .replace('\\', "/");
        cursor = name_end + extra_len + comment_len;

        if raw_name.ends_with('/') {
            continue;
        }
        if raw_name.split('/').any(|seg| seg == "..") || raw_name.starts_with('/') {
            return Err(format!("unsafe zip entry path: {raw_name}"));
        }

        if local_offset + 30 > zip_bytes.len()
            || &zip_bytes[local_offset..local_offset + 4] != b"PK\x03\x04"
        {
            return Err(format!("invalid local header for '{raw_name}'"));
        }
        let lf_name_len = read_u16_le(zip_bytes, local_offset + 26) as usize;
        let lf_extra_len = read_u16_le(zip_bytes, local_offset + 28) as usize;
        let data_start = local_offset + 30 + lf_name_len + lf_extra_len;
        let data_end = data_start + comp_size;
        if data_end > zip_bytes.len() {
            return Err(format!("compressed payload out of bounds for '{raw_name}'"));
        }

        let slice = &zip_bytes[data_start..data_end];
        let decoded = match method {
            0 => slice.to_vec(),
            8 => {
                let mut dec = DeflateDecoder::new(slice);
                let mut out = Vec::with_capacity(uncomp_size);
                dec.read_to_end(&mut out)
                    .map_err(|e| format!("deflate error for '{raw_name}': {e}"))?;
                out
            }
            other => return Err(format!("unsupported zip compression method {other} for '{raw_name}'")),
        };

        if decoded.len() != uncomp_size {
            return Err(format!(
                "size mismatch for '{raw_name}': expected {uncomp_size}, got {}",
                decoded.len()
            ));
        }
        let actual_crc = crc32fast::hash(&decoded);
        if actual_crc != expected_crc {
            return Err(format!(
                "CRC32 mismatch for '{raw_name}': expected 0x{expected_crc:08X}, got 0x{actual_crc:08X}"
            ));
        }
        raw_entries.push((raw_name, decoded));
    }

    // If archive has a single top-level folder (e.g., `my_pack/manifest.json`), strip that prefix.
    let strip_prefix: Option<String> = if raw_entries.iter().any(|(k, _)| k == "manifest.json") {
        None
    } else {
        let prefixes: BTreeSet<&str> = raw_entries
            .iter()
            .filter_map(|(k, _)| k.split('/').next())
            .collect();
        if prefixes.len() == 1 {
            let only = *prefixes.iter().next().unwrap();
            let candidate = format!("{only}/manifest.json");
            if raw_entries.iter().any(|(k, _)| k == &candidate) {
                Some(format!("{only}/"))
            } else {
                None
            }
        } else {
            None
        }
    };

    let mut map = HashMap::with_capacity(raw_entries.len());
    for (k, v) in raw_entries {
        let key = match &strip_prefix {
            Some(prefix) => k.strip_prefix(prefix).unwrap_or(&k).to_string(),
            None => k,
        };
        map.insert(key, v);
    }
    Ok(map)
}

fn read_png_from_candidates<S: PackFileSource + ?Sized>(
    source: &S,
    candidates: &[String],
) -> Result<RgbaImage, String> {
    let mut last_err = String::new();
    for path in candidates {
        match source.read_file(path) {
            Ok(bytes) => return decode_rgba8_png(&bytes),
            Err(err) => last_err = err,
        }
    }
    Err(last_err)
}

fn open_source(path: &Path) -> Result<(Box<dyn PackFileSource>, String), String> {
    if path.is_dir() {
        Ok((
            Box::new(FolderSource {
                root: path.to_path_buf(),
            }),
            "folder".to_string(),
        ))
    } else if path.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        let bytes =
            fs::read(path).map_err(|e| format!("read zip {} failed: {e}", path.display()))?;
        let entries = extract_zip_entries(&bytes)?;
        Ok((Box::new(ZipSource { files: entries }), "zip".to_string()))
    } else {
        Err(format!("unsupported pack path: {}", path.display()))
    }
}

pub fn inspect_pack_summary(path: &Path) -> Result<PackSummary, String> {
    let (src, source_kind) = open_source(path)?;
    let manifest_bytes = src.read_file("manifest.json")?;
    let manifest_str =
        String::from_utf8(manifest_bytes).map_err(|e| format!("manifest not UTF-8: {e}"))?;
    let manifest = parse_manifest_json(&manifest_str)?;
    let has_scene = manifest.scene.is_some();
    let has_tray_layers = !manifest.tray.layers.is_empty();
    Ok(PackSummary {
        id: manifest.id,
        name: manifest.name,
        author: manifest.author,
        schema_version: manifest.schema_version,
        source_kind,
        path: path.to_path_buf(),
        has_pet: manifest.capabilities.has_pet || has_scene,
        has_scene,
        has_tray_layers,
    })
}

pub fn scan_available_packs(roots: &[PathBuf]) -> Vec<PackSummary> {
    let mut packs = Vec::new();
    let mut seen_ids = BTreeSet::new();

    for root in roots {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();

        for path in paths {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if name.starts_with('.') {
                continue;
            }
            let is_candidate = (path.is_dir() && path.join("manifest.json").is_file())
                || (path.is_file()
                    && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("zip")));
            if !is_candidate {
                continue;
            }
            if let Ok(summary) = inspect_pack_summary(&path) {
                if seen_ids.insert(summary.id.clone()) {
                    packs.push(summary);
                }
            }
        }
    }

    packs.sort_by(|a, b| match (a.id == "sprite_aqua_star", b.id == "sprite_aqua_star") {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.id.cmp(&b.id),
    });

    packs
}

struct LoadedAnimation {
    /// Base image and duration per frame.
    frames: Vec<(RgbaImage, u32)>,
    /// Extra size variants per frame (index-aligned with `frames`).
    variants: Vec<Vec<RgbaImage>>,
}

fn load_animation<S: PackFileSource + ?Sized>(
    src: &S,
    id: &str,
    anim: &AnimationDef,
) -> Result<LoadedAnimation, String> {
    let dir = anim.resolved_dir(id);
    let mut frames = Vec::with_capacity(anim.frames.len());
    let mut variants = Vec::with_capacity(anim.frames.len());
    for frame in &anim.frames {
        let base = read_png_from_candidates(src, &[format!("{dir}/{}", frame.file())])
            .map_err(|e| format!("animation '{id}': {e}"))?;
        let mut extra = Vec::new();
        for (_, name) in frame.size_variants() {
            extra.push(
                read_png_from_candidates(src, &[format!("{dir}/{name}")])
                    .map_err(|e| format!("animation '{id}': {e}"))?,
            );
        }
        frames.push((base, frame.duration_ms()));
        variants.push(extra);
    }
    Ok(LoadedAnimation { frames, variants })
}

/// Loads a pack. `fallback_img` is the app icon, shown in the tray when the pack has no tray
/// layers. `preferred_src` is unused (frames are scaled to `target_px` from the best variant).
pub fn load_pack_from_path(
    path: &Path,
    target_px: u32,
    _preferred_src: u32,
    needs_pad: bool,
    fallback_img: RgbaImage,
) -> Result<LoadedPackV2, String> {
    let (src, source_kind) = open_source(path)?;
    let manifest_bytes = src.read_file("manifest.json")?;
    let manifest_str =
        String::from_utf8(manifest_bytes).map_err(|e| format!("manifest not UTF-8: {e}"))?;
    let manifest = parse_manifest_json(&manifest_str)?;

    // Every animation used by a scene layer or tray layer is loaded once.
    let mut used: BTreeSet<&str> = BTreeSet::new();
    if let Some(scene) = &manifest.scene {
        used.extend(scene.layers.iter().filter_map(|l| l.animation.as_deref()));
    }
    used.extend(manifest.tray.layers.iter().map(|l| l.animation.as_str()));
    let mut anims: HashMap<String, LoadedAnimation> = HashMap::new();
    let mut loaded_raw_frames = 0usize;
    for id in used {
        let def = &manifest.animations[id];
        let la = load_animation(src.as_ref(), id, def)?;
        loaded_raw_frames += la.frames.len();
        anims.insert(id.to_string(), la);
    }

    let scene = manifest.scene.as_ref().map(|scene_def| {
        let mut upgraded_def = scene_def.clone();
        crate::scene::upgrade_embedded_layer_tints(&mut upgraded_def);
        let mut layer_frames = HashMap::new();
        for layer in &upgraded_def.layers {
            if let Some(a) = layer.animation.as_deref().and_then(|id| anims.get(id)) {
                layer_frames.insert(layer.id.clone(), a.frames.clone());
            }
        }
        LoadedScene::new(upgraded_def, layer_frames)
    });

    let tray = if manifest.tray.layers.is_empty() {
        None
    } else {
        let mut defs: Vec<&TrayLayerDef> = manifest.tray.layers.iter().collect();
        defs.sort_by_key(|l| l.z_index);
        let mut layers = Vec::new();
        let mut frames = HashMap::new();
        let mut owned: Vec<(String, Vec<Vec<&RgbaImage>>, &TrayLayerDef)> = Vec::new();
        for def in defs {
            let anim = &manifest.animations[&def.animation];
            let la = &anims[&def.animation];
            let layer = def.to_layer(anim);
            frames.insert(layer.id.clone(), la.frames.clone());
            layers.push(layer);
            let variants: Vec<Vec<&RgbaImage>> = la
                .frames
                .iter()
                .zip(&la.variants)
                .map(|((base, _), extra)| std::iter::once(base).chain(extra.iter()).collect())
                .collect();
            owned.push((def.animation.clone(), variants, def));
        }
        let inputs: Vec<ComposerLayerInput<'_>> = owned
            .iter()
            .map(|(key, variants, def)| ComposerLayerInput {
                anim_key: key,
                x: def.x,
                y: def.y,
                scale: def.scale,
                opacity: def.opacity,
                frames: variants.clone(),
            })
            .collect();
        let mut sized = SizedFrameCache::default();
        let composer = TrayComposer::build(&inputs, target_px, &mut sized);
        Some(LoadedTray { layers, frames, composer })
    };

    // The legacy frame cache only ever holds the app icon (packs without tray layers).
    let cache = LazyTrayCache::new(
        target_px,
        fallback_img.width,
        needs_pad,
        HashMap::new(),
        HashMap::new(),
        HashMap::new(),
        fallback_img.clone(),
    );
    let pet_cache = LazyTrayCache::new(
        fallback_img.width,
        fallback_img.width,
        false,
        HashMap::new(),
        HashMap::new(),
        HashMap::new(),
        fallback_img,
    );

    Ok(LoadedPackV2 {
        manifest,
        pack_path: path.to_path_buf(),
        source_kind,
        loaded_raw_frames,
        is_fallback: false,
        cache,
        pet_cache,
        scene,
        tray,
    })
}

pub fn build_fallback_pack(target_px: u32, fallback_img: RgbaImage) -> LoadedPackV2 {
    let manifest = parse_manifest_json(
        r#"{"schema_version": 2, "id": "fallback", "name": "Embedded Fallback"}"#,
    )
    .expect("built-in fallback manifest valid");

    let pet_cache = LazyTrayCache::new(
        fallback_img.width,
        fallback_img.width,
        false,
        HashMap::new(),
        HashMap::new(),
        HashMap::new(),
        fallback_img.clone(),
    );
    let cache = LazyTrayCache::new(
        target_px,
        fallback_img.width,
        fallback_img.width != target_px,
        HashMap::new(),
        HashMap::new(),
        HashMap::new(),
        fallback_img,
    );

    LoadedPackV2 {
        manifest,
        pack_path: PathBuf::from("embedded://32x32.png"),
        source_kind: "embedded".to_string(),
        loaded_raw_frames: 1,
        is_fallback: true,
        cache,
        pet_cache,
        scene: None,
        tray: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::MoodTintLevel;
    use flate2::write::DeflateEncoder;
    use flate2::Compression;
    use std::io::Write;

    fn build_test_zip(entries: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();

        for (name, data, deflate) in entries {
            let local_off = out.len() as u32;
            let crc = crc32fast::hash(data);
            let uncomp_len = data.len() as u32;
            let (method, payload): (u16, Vec<u8>) = if *deflate {
                let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
                enc.write_all(data).unwrap();
                (8, enc.finish().unwrap())
            } else {
                (0, data.to_vec())
            };
            let comp_len = payload.len() as u32;
            let name_bytes = name.as_bytes();

            // Local file header
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&comp_len.to_le_bytes());
            out.extend_from_slice(&uncomp_len.to_le_bytes());
            out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(&payload);

            // Central directory header
            cd.extend_from_slice(b"PK\x01\x02");
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&method.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&crc.to_le_bytes());
            cd.extend_from_slice(&comp_len.to_le_bytes());
            cd.extend_from_slice(&uncomp_len.to_le_bytes());
            cd.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&local_off.to_le_bytes());
            cd.extend_from_slice(name_bytes);
        }

        let cd_off = out.len() as u32;
        let cd_size = cd.len() as u32;
        out.extend_from_slice(&cd);

        // EOCD
        out.extend_from_slice(b"PK\x05\x06");
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    const HERO_PNG: &[u8] =
        include_bytes!("../../../assets/packs/sprite_aqua_star/scene/layers/hero_star/frame_01.png");

    const ZIP_PACK_MANIFEST: &[u8] = br#"{
      "schema_version": 2,
      "id": "zip_test_pack",
      "name": "Zip Test Pack",
      "animations": {
        "spin": { "name": "Spin", "playback": "speed", "fps_range": [2.0, 8.0],
                  "frames": [{ "file": "a1.png", "ms": 400 }] }
      },
      "tray": { "layers": [ { "id": "main", "animation": "spin", "metric": "cpu.usage" } ] },
      "scene": { "width": 128, "height": 64, "layers": [
        { "id": "sprite_a", "name": "Left Sprite", "animation": "spin", "metric": "cpu.usage" } ] }
    }"#;

    #[test]
    fn loads_zip_pack_with_animation_scene_and_tray_layers() {
        let zip_bytes = build_test_zip(&[
            ("zip_test_pack/manifest.json", ZIP_PACK_MANIFEST, true),
            ("zip_test_pack/scene/animations/spin/a1.png", HERO_PNG, false),
        ]);
        let tmp = std::env::temp_dir().join("pulsesprite_anim_zip_test.zip");
        fs::write(&tmp, zip_bytes).unwrap();
        let loaded = load_pack_from_path(&tmp, 16, 16, false, RgbaImage::new_transparent(16, 16))
            .expect("animation zip loads");
        let _ = fs::remove_file(&tmp);

        assert_eq!(loaded.source_kind, "zip");
        let scene = loaded.scene.as_ref().expect("scene");
        assert_eq!(scene.def.width, 128);
        assert_eq!(scene.layer_frames["sprite_a"].len(), 1);
        let tray = loaded.tray.as_ref().expect("tray layers");
        assert_eq!(tray.layers.len(), 1);
        assert_eq!(tray.layers[0].id, "tray:main");
        assert_eq!(tray.frames["tray:main"].len(), 1);
        assert_eq!(tray.composer.size(), 16);
    }

    #[test]
    fn missing_animation_frame_is_a_load_error() {
        let zip_bytes = build_test_zip(&[("p/manifest.json", ZIP_PACK_MANIFEST, true)]);
        let tmp = std::env::temp_dir().join("pulsesprite_anim_missing_test.zip");
        fs::write(&tmp, zip_bytes).unwrap();
        let err = load_pack_from_path(&tmp, 16, 16, false, RgbaImage::new_transparent(16, 16))
            .err()
            .expect("must fail");
        let _ = fs::remove_file(&tmp);
        assert!(err.contains("animation 'spin'"), "{err}");
    }

    #[test]
    fn pack_without_tray_layers_shows_the_app_icon_without_overlays() {
        let manifest = br#"{"schema_version":2,"id":"no_tray","name":"No Tray"}"#;
        let zip_bytes = build_test_zip(&[("no_tray/manifest.json", manifest, false)]);
        let tmp = std::env::temp_dir().join("pulsesprite_no_tray_test.zip");
        fs::write(&tmp, zip_bytes).unwrap();
        let mut icon = RgbaImage::new_transparent(16, 16);
        icon.set_pixel(3, 3, [200, 10, 10, 255]);
        let mut loaded = load_pack_from_path(&tmp, 16, 16, false, icon.clone()).expect("loads");
        let _ = fs::remove_file(&tmp);

        assert!(loaded.tray.is_none());
        assert!(loaded.scene.is_none());
        // Fill gauge and mood tint are not applied: the frame is the plain app icon.
        let frames = loaded.cache.get_or_composite(
            "calm",
            MoodTintLevel::Hot,
            crate::bindings::FillStyle::Backdrop,
            6,
            "#36d7cf",
        );
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].rgba, icon.rgba);
    }

    #[test]
    fn loads_real_disk_pack_sprite_aqua_star_and_renders() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("packs");
        let found = scan_available_packs(&[root.clone()]);
        assert_eq!(found.first().map(|p| p.id.as_str()), Some("sprite_aqua_star"));
        assert!(found.iter().any(|p| p.id == "sprite_aqua_star" && p.has_scene));

        let fallback = RgbaImage::new_transparent(16, 16);
        let loaded = load_pack_from_path(&root.join("sprite_aqua_star"), 16, 16, false, fallback)
            .expect("sprite_aqua_star should load");
        assert_eq!(loaded.manifest.id, "sprite_aqua_star");
        let scene = loaded.scene.as_ref().expect("sprite_aqua_star must contain scene");
        assert_eq!(scene.def.width, 64);
        assert_eq!(scene.def.height, 64);
        assert_eq!(scene.def.layers.len(), 5);
        let waterline = scene
            .def
            .layers
            .iter()
            .find(|l| l.id == "waterline")
            .expect("waterline layer exists");
        assert_eq!(waterline.tint_palette, crate::TintPalette::None);
        let hero_tint = scene
            .def
            .layers
            .iter()
            .find(|l| l.id == "hero_tint")
            .expect("hero_tint layer exists");
        assert_eq!(hero_tint.kind, crate::SceneLayerKind::Tint);
        assert_eq!(hero_tint.target_layer_id.as_deref(), Some("hero_star"));
        assert_eq!(scene.layer_frames["waterline"].len(), 44);
        assert_eq!(scene.layer_frames["hero_star"].len(), 12);
        assert_eq!(scene.layer_frames["prop_pinwheel"].len(), 8);
        assert_eq!(scene.layer_frames["glass_frame"].len(), 1);

        let mut rt = crate::scene::SceneRuntime::default();
        let frame = rt.render_scene(scene, None, None, 100);
        assert_eq!(frame.image.width, 64);
        assert_eq!(frame.image.height, 64);

        // The tray plays the same 12-frame star animation as the desktop sprite.
        let tray = loaded.tray.as_ref().expect("aqua star defines a tray layer");
        assert_eq!(tray.layers.len(), 1);
        assert_eq!(tray.frames["tray:star"].len(), 12);
        assert_eq!(tray.layers[0].animation.as_deref(), Some("star_spin"));
        assert_eq!(
            tray.layers[0].frames.len(),
            scene.layer_frames["hero_star"].len(),
            "same frames as the desktop layer"
        );
    }

    /// `cargo test -p pulsesprite-core dump_tray_icons -- --ignored` writes the aqua star tray icon
    /// (frames 1-3 at 16/24/32 px, plus 8x enlarged copies) to `/tmp/ps_tray_dump` for inspection.
    #[test]
    #[ignore]
    fn dump_tray_icons_for_inspection() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/sprite_aqua_star");
        let out = PathBuf::from("/tmp/ps_tray_dump");
        fs::create_dir_all(&out).unwrap();
        let write = |name: &str, img: &RgbaImage| {
            let file = fs::File::create(out.join(name)).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), img.width, img.height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&img.rgba).unwrap();
        };
        for px in [16u32, 24, 32] {
            let mut loaded =
                load_pack_from_path(&root, px, px, false, RgbaImage::new_transparent(32, 32)).unwrap();
            let tray = loaded.tray.as_mut().unwrap();
            for f in 0..3usize {
                let img = tray.composer.compose(&[Some(f)]).clone();
                write(&format!("tray_{px}px_frame{}.png", f + 1), &img);
                write(&format!("tray_{px}px_frame{}_x8.png", f + 1), &crate::scale_nearest(&img, px * 8));
            }
        }
    }

    /// Composed tray frame of the aqua star after the resolver's mood tint at `temp_c`.
    fn tinted_tray_frame(temp_c: f64) -> RgbaImage {
        use crate::bindings::preset_daily_balanced;
        use crate::resolver::BindingResolver;
        use pulsesprite_telemetry::{RawTelemetrySample, TelemetrySnapshot};
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/sprite_aqua_star");
        let mut loaded = load_pack_from_path(&root, 32, 32, false, RgbaImage::new_transparent(32, 32)).unwrap();
        let profile = loaded.manifest.default_bindings.clone().unwrap_or_else(preset_daily_balanced);
        let mut resolver = BindingResolver::new(profile);
        let snap = TelemetrySnapshot::from_raw(RawTelemetrySample {
            timestamp: 1,
            platform: "macos".into(),
            cpu_usage: Some((50.0, "t".into())),
            memory: Some((5000.0, 10_000.0, 50.0, "t".into())),
            temp_cpu_c: Some((temp_c, "t".into())),
            ..Default::default()
        });
        let vis = resolver.process_telemetry(&snap, 0);
        let body = loaded.tray.as_mut().unwrap().composer.compose(&[Some(0)]).clone();
        crate::tint_and_fill_body(
            &body,
            vis.mood_tint,
            vis.tint_color.as_deref(),
            (vis.tint_strength * 100.0).round() as u8,
            crate::bindings::FillStyle::None,
            0,
            "#36d7cf",
            0,
        )
    }

    #[test]
    fn hot_cpu_temperature_tints_the_composed_tray_star() {
        let cool = tinted_tray_frame(50.0);
        let hot = tinted_tray_frame(85.0);
        let red_sum = |i: &RgbaImage| i.rgba.chunks(4).filter(|p| p[3] > 0).map(|p| p[0] as u32).sum::<u32>();
        let blue_sum = |i: &RgbaImage| i.rgba.chunks(4).filter(|p| p[3] > 0).map(|p| p[2] as u32).sum::<u32>();
        assert_ne!(cool, hot, "temperature must change the tray image");
        assert!(red_sum(&hot) > red_sum(&cool));
        assert!(blue_sum(&hot) < blue_sum(&cool));
    }

    #[test]
    #[ignore]
    fn dump_tint_comparison() {
        let out = PathBuf::from("/tmp/ps_tray_dump");
        fs::create_dir_all(&out).unwrap();
        for (name, t) in [("tint_50", 50.0), ("tint_85", 85.0)] {
            let img = crate::scale_nearest(&tinted_tray_frame(t), 256);
            let file = fs::File::create(out.join(format!("{name}.png"))).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), img.width, img.height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&img.rgba).unwrap();
        }
    }
}
