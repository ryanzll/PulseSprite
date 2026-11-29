use crate::compositor::{decode_rgba8_png, LazyTrayCache, RgbaImage};
use crate::manifest::{parse_manifest_json, PackManifestV2};
use crate::scene::LoadedScene;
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
    Ok(PackSummary {
        id: manifest.id,
        name: manifest.name,
        author: manifest.author,
        schema_version: manifest.schema_version,
        source_kind,
        path: path.to_path_buf(),
        has_pet: manifest.capabilities.has_pet || has_scene,
        has_scene,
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

fn load_size_assets<S: PackFileSource + ?Sized>(
    src: &S,
    manifest: &PackManifestV2,
    size_px: u32,
) -> Result<(
    usize,
    HashMap<String, Vec<(RgbaImage, u32)>>,
    HashMap<String, Vec<RgbaImage>>,
    HashMap<String, String>,
), String> {
    let mut raw_count = 0usize;
    let mut raw_states: HashMap<String, Vec<(RgbaImage, u32)>> = HashMap::new();

    for (state_name, state_def) in &manifest.tray.states {
        let mut list = Vec::with_capacity(state_def.frames.len());
        for frame in &state_def.frames {
            let fname = frame.file();
            let candidates = vec![
                format!("tray/{size_px}/base/{fname}"),
                format!("tray/{size_px}/{fname}"),
                format!("{size_px}/base/{fname}"),
            ];
            let img = read_png_from_candidates(src, &candidates)?;
            raw_count += 1;
            list.push((img, frame.duration_ms()));
        }
        raw_states.insert(state_name.clone(), list);
    }

    let mut raw_props: HashMap<String, Vec<RgbaImage>> = HashMap::new();
    let mut prop_aliases: HashMap<String, String> = HashMap::new();

    for (prop_name, prop_def) in &manifest.tray.props {
        if let Some(source_id) = &prop_def.source {
            if source_id.starts_with("builtin:") && prop_def.frames.is_empty() {
                prop_aliases.insert(prop_name.clone(), source_id.clone());
                continue;
            }
        }
        if prop_def.frames.is_empty() {
            continue;
        }
        let mut imgs = Vec::with_capacity(prop_def.frames.len());
        for fname in &prop_def.frames {
            let candidates = vec![
                format!("tray/{size_px}/props/{fname}"),
                format!("tray/props/{size_px}/{fname}"),
                format!("{size_px}/props/{fname}"),
            ];
            let img = read_png_from_candidates(src, &candidates)?;
            raw_count += 1;
            imgs.push(img);
        }
        raw_props.insert(prop_name.clone(), imgs);
    }

    Ok((raw_count, raw_states, raw_props, prop_aliases))
}

pub fn load_pack_from_path(
    path: &Path,
    target_px: u32,
    preferred_src: u32,
    needs_pad: bool,
    fallback_img: RgbaImage,
) -> Result<LoadedPackV2, String> {
    let (src, source_kind) = open_source(path)?;
    let manifest_bytes = src.read_file("manifest.json")?;
    let manifest_str =
        String::from_utf8(manifest_bytes).map_err(|e| format!("manifest not UTF-8: {e}"))?;
    let manifest = parse_manifest_json(&manifest_str)?;

    let src_size = if manifest.tray.sizes.contains(&preferred_src) {
        preferred_src
    } else if manifest.tray.sizes.contains(&32) {
        32
    } else {
        *manifest
            .tray
            .sizes
            .first()
            .ok_or_else(|| "manifest.tray.sizes empty".to_string())?
    };

    let (loaded_raw_frames, raw_states, raw_props, prop_aliases) =
        load_size_assets(src.as_ref(), &manifest, src_size)?;

    let pet_src_size = manifest
        .tray
        .sizes
        .iter()
        .copied()
        .max()
        .unwrap_or(src_size);

    let pet_cache = if pet_src_size != src_size {
        if let Ok((_, pet_states, pet_props, pet_aliases)) =
            load_size_assets(src.as_ref(), &manifest, pet_src_size)
        {
            LazyTrayCache::new(
                pet_src_size,
                pet_src_size,
                false,
                pet_states,
                pet_props,
                pet_aliases,
                fallback_img.clone(),
            )
        } else {
            LazyTrayCache::new(
                src_size,
                src_size,
                false,
                raw_states.clone(),
                raw_props.clone(),
                prop_aliases.clone(),
                fallback_img.clone(),
            )
        }
    } else {
        LazyTrayCache::new(
            src_size,
            src_size,
            false,
            raw_states.clone(),
            raw_props.clone(),
            prop_aliases.clone(),
            fallback_img.clone(),
        )
    };

    let cache = LazyTrayCache::new(
        target_px,
        src_size,
        needs_pad,
        raw_states,
        raw_props,
        prop_aliases,
        fallback_img,
    );

    let scene = if let Some(ref scene_def) = manifest.scene {
        let mut upgraded_def = scene_def.clone();
        crate::scene::upgrade_embedded_layer_tints(&mut upgraded_def);
        let mut layer_frames = HashMap::with_capacity(upgraded_def.layers.len());
        for layer in &upgraded_def.layers {
            if layer.kind == crate::SceneLayerKind::Tint {
                continue;
            }
            let mut frames = Vec::with_capacity(layer.frames.len());
            for frame in &layer.frames {
                let fname = frame.file();
                let candidates = vec![
                    format!("scene/layers/{}/{fname}", layer.id),
                    format!("scene/{fname}"),
                ];
                let img = read_png_from_candidates(src.as_ref(), &candidates)?;
                frames.push((img, frame.duration_ms()));
            }
            layer_frames.insert(layer.id.clone(), frames);
        }
        Some(LoadedScene {
            def: upgraded_def,
            layer_frames,
        })
    } else {
        None
    };

    Ok(LoadedPackV2 {
        manifest,
        pack_path: path.to_path_buf(),
        source_kind,
        loaded_raw_frames,
        is_fallback: false,
        cache,
        pet_cache,
        scene,
    })
}

pub fn build_fallback_pack(target_px: u32, fallback_img: RgbaImage) -> LoadedPackV2 {
    let manifest = parse_manifest_json(
        r#"{
          "schema_version": 2,
          "id": "fallback",
          "name": "Embedded Fallback",
          "tray": {
            "sizes": [32],
            "states": { "calm": { "frames": ["fallback.png"] } },
            "props": {}
          }
        }"#,
    )
    .expect("built-in fallback manifest valid");

    let mut raw_states = HashMap::new();
    raw_states.insert("calm".to_string(), vec![(fallback_img.clone(), 500)]);

    let pet_cache = LazyTrayCache::new(
        fallback_img.width,
        fallback_img.width,
        false,
        raw_states.clone(),
        HashMap::new(),
        HashMap::new(),
        fallback_img.clone(),
    );

    let cache = LazyTrayCache::new(
        target_px,
        fallback_img.width,
        fallback_img.width != target_px,
        raw_states,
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

    #[test]
    fn extracts_stored_and_deflated_zip_packs_with_top_folder() {
        let png_bytes = include_bytes!("../../../assets/packs/sprite_aqua_star/tray/16/base/calm_01.png");
        let manifest = br#"{
          "schema_version": 2,
          "id": "zip_test_pack",
          "name": "Zip Test Pack",
          "tray": {
            "sizes": [16],
            "states": { "calm": { "frames": [{ "file": "calm_01.png", "ms": 900 }] } },
            "props": { "mem_bar": { "source": "builtin:mem_bar", "driver": "level" } }
          }
        }"#;

        let zip_bytes = build_test_zip(&[
            ("zip_test_pack/manifest.json", manifest, true),
            ("zip_test_pack/tray/16/base/calm_01.png", png_bytes, false),
        ]);

        let tmp = std::env::temp_dir().join("pulsesprite_zip_test_pack.zip");
        fs::write(&tmp, zip_bytes).unwrap();
        let fallback = RgbaImage::new_transparent(16, 16);
        let mut loaded = load_pack_from_path(&tmp, 16, 16, false, fallback).expect("zip pack loads");
        let _ = fs::remove_file(&tmp);

        assert_eq!(loaded.source_kind, "zip");
        assert_eq!(loaded.manifest.id, "zip_test_pack");
        let frames_none = loaded
            .cache
            .get_or_composite("calm", MoodTintLevel::Warm, crate::bindings::FillStyle::None, 0, "#36d7cf");
        assert_eq!(frames_none.len(), 1);
        assert_eq!(frames_none[0].duration_ms, 900);
        let frames_wave = loaded
            .cache
            .get_or_composite("calm", MoodTintLevel::Warm, crate::bindings::FillStyle::Backdrop, 4, "#36d7cf");
        assert_eq!(frames_wave.len(), 4);
        assert_eq!(frames_wave[0].duration_ms, 500);
        assert!(loaded.scene.is_none());
    }

    #[test]
    fn loads_zip_pack_with_multi_layer_scene_and_tray_assets() {
        let png_bytes = include_bytes!("../../../assets/packs/sprite_aqua_star/tray/32/base/calm_01.png");
        let manifest = br#"{
          "schema_version": 2,
          "id": "scene_zip_test",
          "name": "Scene Zip Test",
          "tray": {
            "sizes": [16, 32],
            "states": { "calm": { "frames": [{ "file": "calm_01.png", "ms": 800 }] } },
            "props": {}
          },
          "scene": {
            "width": 128,
            "height": 64,
            "layers": [
              {
                "id": "sprite_a",
                "name": "Left Sprite",
                "x": 0,
                "y": 0,
                "frames": [{ "file": "a1.png", "ms": 400 }],
                "metric": "cpu.usage",
                "playback": "speed"
              }
            ],
            "composite_rules": []
          }
        }"#;

        let zip_bytes = build_test_zip(&[
            ("scene_zip_test/manifest.json", manifest, true),
            ("scene_zip_test/tray/16/base/calm_01.png", png_bytes, false),
            ("scene_zip_test/tray/32/base/calm_01.png", png_bytes, false),
            ("scene_zip_test/scene/layers/sprite_a/a1.png", png_bytes, false),
        ]);

        let tmp = std::env::temp_dir().join("pulsesprite_scene_zip_test.zip");
        fs::write(&tmp, zip_bytes).unwrap();
        let fallback = RgbaImage::new_transparent(16, 16);
        let loaded = load_pack_from_path(&tmp, 16, 16, false, fallback).expect("scene zip loads");
        let _ = fs::remove_file(&tmp);

        assert_eq!(loaded.loaded_raw_frames, 1);
        let scene = loaded.scene.expect("loaded.scene should be Some");
        assert_eq!(scene.def.width, 128);
        assert_eq!(scene.def.height, 64);
        assert_eq!(scene.layer_frames["sprite_a"].len(), 1);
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
    }
}
