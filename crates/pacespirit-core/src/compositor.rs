use crate::bindings::MoodTintLevel;
use crate::builtin_props::render_builtin_prop_frames;
use std::collections::HashMap;
use std::io::Cursor;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl RgbaImage {
    pub fn new_transparent(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            rgba: vec![0u8; (width * height * 4) as usize],
        }
    }

    pub fn get_pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let idx = ((y * self.width + x) * 4) as usize;
        [
            self.rgba[idx],
            self.rgba[idx + 1],
            self.rgba[idx + 2],
            self.rgba[idx + 3],
        ]
    }

    pub fn set_pixel(&mut self, x: u32, y: u32, px: [u8; 4]) {
        if x < self.width && y < self.height {
            let idx = ((y * self.width + x) * 4) as usize;
            self.rgba[idx..idx + 4].copy_from_slice(&px);
        }
    }
}

#[derive(Debug, Clone)]
pub struct TrayFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub duration_ms: u32,
}

pub fn decode_rgba8_png(bytes: &[u8]) -> Result<RgbaImage, String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| format!("png header error: {e}"))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("png decode error: {e}"))?;
    let raw = &buf[..info.buffer_size()];

    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in raw.chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &g in raw {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in raw.chunks_exact(2) {
                out.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
            out
        }
        other => return Err(format!("unsupported PNG color type: {other:?}")),
    };

    Ok(RgbaImage {
        width: info.width,
        height: info.height,
        rgba,
    })
}

pub fn scale_nearest(src: &RgbaImage, target_px: u32) -> RgbaImage {
    if src.width == target_px && src.height == target_px {
        return src.clone();
    }
    let mut out = RgbaImage::new_transparent(target_px, target_px);
    for y in 0..target_px {
        let sy = (y * src.height) / target_px;
        for x in 0..target_px {
            let sx = (x * src.width) / target_px;
            out.set_pixel(x, y, src.get_pixel(sx, sy));
        }
    }
    out
}

pub fn pad_centered(img: &RgbaImage, target_px: u32) -> RgbaImage {
    if img.width == target_px && img.height == target_px {
        return img.clone();
    }
    if img.width <= target_px && img.height <= target_px {
        let mut canvas = RgbaImage::new_transparent(target_px, target_px);
        let off_x = (target_px - img.width) / 2;
        let off_y = (target_px - img.height) / 2;
        for y in 0..img.height {
            for x in 0..img.width {
                canvas.set_pixel(x + off_x, y + off_y, img.get_pixel(x, y));
            }
        }
        canvas
    } else {
        scale_nearest(img, target_px)
    }
}

pub fn blend_source_over(base: &RgbaImage, overlay: &RgbaImage) -> RgbaImage {
    let mut out = base.rgba.clone();
    let w = base.width.min(overlay.width);
    let h = base.height.min(overlay.height);

    for y in 0..h {
        for x in 0..w {
            let dst_idx = ((y * base.width + x) * 4) as usize;
            let src_idx = ((y * overlay.width + x) * 4) as usize;

            let sa = overlay.rgba[src_idx + 3] as f32 / 255.0;
            if sa <= 0.0 {
                continue;
            }
            if sa >= 1.0 {
                out[dst_idx..dst_idx + 4].copy_from_slice(&overlay.rgba[src_idx..src_idx + 4]);
                continue;
            }

            let da = out[dst_idx + 3] as f32 / 255.0;
            let out_a = sa + da * (1.0 - sa);
            if out_a <= 0.0 {
                out[dst_idx..dst_idx + 4].fill(0);
                continue;
            }
            for c in 0..3 {
                let sc = overlay.rgba[src_idx + c] as f32 / 255.0;
                let dc = out[dst_idx + c] as f32 / 255.0;
                let oc = (sc * sa + dc * da * (1.0 - sa)) / out_a;
                out[dst_idx + c] = (oc * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            out[dst_idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    RgbaImage {
        width: base.width,
        height: base.height,
        rgba: out,
    }
}

/// Applies procedural mood tinting to opaque interior pixels while strictly preserving
/// dark silhouette outlines (`r < 64 && g < 64 && b < 64`).
pub fn apply_mood_tint(img: &RgbaImage, tint: MoodTintLevel) -> RgbaImage {
    if tint == MoodTintLevel::Normal {
        return img.clone();
    }
    let (target_rgb, alpha_blend) = match tint {
        MoodTintLevel::Normal => return img.clone(),
        MoodTintLevel::Warm => ([255.0f32, 148.0, 52.0], 0.24f32),
        MoodTintLevel::Hot => ([255.0f32, 68.0, 48.0], 0.44f32),
    };

    let mut out = img.rgba.clone();
    for px in out.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        if px[0] < 64 && px[1] < 64 && px[2] < 64 {
            continue;
        }
        for c in 0..3 {
            let mixed = px[c] as f32 * (1.0 - alpha_blend) + target_rgb[c] * alpha_blend;
            px[c] = mixed.round().clamp(0.0, 255.0) as u8;
        }
    }
    RgbaImage {
        width: img.width,
        height: img.height,
        rgba: out,
    }
}

fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    a.max(1)
}

fn lcm_capped(a: usize, b: usize, cap: usize) -> usize {
    if a == 0 || b == 0 {
        return a.max(b).max(1);
    }
    ((a / gcd(a, b)) * b).min(cap).max(1)
}

pub struct LazyTrayCache {
    target_px: u32,
    src_size: u32,
    needs_pad: bool,
    raw_states: HashMap<String, Vec<(RgbaImage, u32)>>,
    raw_props: HashMap<String, Vec<RgbaImage>>,
    prop_aliases: HashMap<String, String>,
    cache: HashMap<(String, MoodTintLevel, String), Vec<TrayFrame>>,
    fallback_frames: Vec<TrayFrame>,
}

impl LazyTrayCache {
    pub fn new(
        target_px: u32,
        src_size: u32,
        needs_pad: bool,
        raw_states: HashMap<String, Vec<(RgbaImage, u32)>>,
        raw_props: HashMap<String, Vec<RgbaImage>>,
        prop_aliases: HashMap<String, String>,
        fallback_img: RgbaImage,
    ) -> Self {
        let fb_final = if needs_pad || fallback_img.width != target_px || fallback_img.height != target_px
        {
            pad_centered(&fallback_img, target_px)
        } else {
            fallback_img
        };
        Self {
            target_px,
            src_size,
            needs_pad,
            raw_states,
            raw_props,
            prop_aliases,
            cache: HashMap::new(),
            fallback_frames: vec![TrayFrame {
                width: fb_final.width,
                height: fb_final.height,
                rgba: fb_final.rgba,
                duration_ms: 500,
            }],
        }
    }

    pub fn cached_combo_count(&self) -> usize {
        self.cache.len()
    }

    pub fn target_px(&self) -> u32 {
        self.target_px
    }

    fn resolve_state_frames(&self, state: &str) -> Option<&Vec<(RgbaImage, u32)>> {
        if let Some(v) = self.raw_states.get(state) {
            return Some(v);
        }
        let fallback_chain: &[&str] = match state {
            "calm" => &["idle", "active", "busy"],
            "active" => &["busy", "calm", "idle"],
            "intense" => &["busy", "active", "calm", "idle"],
            "hot" => &["intense", "busy", "active", "calm", "idle"],
            "fan" => &["active", "busy", "calm", "idle"],
            "idle" => &["calm"],
            "busy" => &["active", "intense"],
            _ => &["calm", "idle", "active", "busy"],
        };
        for cand in fallback_chain {
            if let Some(v) = self.raw_states.get(*cand) {
                return Some(v);
            }
        }
        self.raw_states.values().next()
    }

    fn resolve_prop_frames(&self, prop: &str) -> Vec<RgbaImage> {
        if prop == "none" || prop == "builtin:none" || prop.is_empty() {
            return Vec::new();
        }
        if let Some(frames) = self.raw_props.get(prop) {
            if !frames.is_empty() {
                return frames.clone();
            }
        }
        if let Some(alias) = self.prop_aliases.get(prop) {
            if alias.starts_with("builtin:") {
                if let Some(frames) = render_builtin_prop_frames(alias, self.src_size) {
                    return frames;
                }
            }
        }
        if prop.starts_with("builtin:") {
            if let Some(frames) = render_builtin_prop_frames(prop, self.src_size) {
                return frames;
            }
        }
        let mapped_builtin = match prop {
            "mem" | "mem_bar" => Some("builtin:mem_bar"),
            "fan" | "windmill" => Some("builtin:windmill"),
            "temp" | "thermometer" => Some("builtin:thermometer"),
            "battery" => Some("builtin:battery"),
            "bolt" => Some("builtin:bolt"),
            "disk" => Some("builtin:disk"),
            "alert" => Some("builtin:alert"),
            _ => None,
        };
        if let Some(b_id) = mapped_builtin {
            if let Some(frames) = render_builtin_prop_frames(b_id, self.src_size) {
                return frames;
            }
        }
        Vec::new()
    }

    pub fn get_or_composite(
        &mut self,
        state: &str,
        mood: MoodTintLevel,
        prop: &str,
    ) -> &[TrayFrame] {
        let key = (state.to_string(), mood, prop.to_string());
        if !self.cache.contains_key(&key) {
            let built = self.build_combo(state, mood, prop);
            self.cache.insert(key.clone(), built);
        }
        self.cache
            .get(&key)
            .map(Vec::as_slice)
            .unwrap_or(&self.fallback_frames)
    }

    fn build_combo(&self, state: &str, mood: MoodTintLevel, prop: &str) -> Vec<TrayFrame> {
        let Some(base_frames) = self.resolve_state_frames(state) else {
            return self.fallback_frames.clone();
        };
        if base_frames.is_empty() {
            return self.fallback_frames.clone();
        }
        let prop_frames = self.resolve_prop_frames(prop);
        let total_frames = if prop_frames.is_empty() {
            base_frames.len()
        } else {
            lcm_capped(base_frames.len(), prop_frames.len(), 8)
        };

        let mut out = Vec::with_capacity(total_frames);
        for idx in 0..total_frames {
            let (ref raw_base, raw_ms) = base_frames[idx % base_frames.len()];
            let tinted = if state == "hot" && mood == MoodTintLevel::Hot {
                // Avoid double-reddening frames that are already dedicated hot assets.
                raw_base.clone()
            } else {
                apply_mood_tint(raw_base, mood)
            };
            let composited = if prop_frames.is_empty() {
                tinted
            } else {
                let p_img = &prop_frames[idx % prop_frames.len()];
                blend_source_over(&tinted, p_img)
            };
            let final_img = if self.needs_pad
                || composited.width != self.target_px
                || composited.height != self.target_px
            {
                pad_centered(&composited, self.target_px)
            } else {
                composited
            };
            let duration_ms = if prop_frames.len() > 1 && base_frames.len() > 1 {
                raw_ms.min(500)
            } else {
                raw_ms
            };
            out.push(TrayFrame {
                width: final_img.width,
                height: final_img.height,
                rgba: final_img.rgba,
                duration_ms,
            });
        }
        out
    }
}

pub struct FrameScheduler;

impl FrameScheduler {
    /// Computes the next frame display delay in milliseconds honoring per-frame durations
    /// while strictly enforcing the <= 4.0 fps anti-flicker ceiling (avg >= 250ms/frame).
    pub fn effective_delay_ms(
        frames: &[TrayFrame],
        frame_idx: usize,
        speed_multiplier: f64,
    ) -> u64 {
        if frames.is_empty() {
            return 500;
        }
        let sum_ms: f64 = frames.iter().map(|f| f.duration_ms as f64).sum();
        let avg_ms = (sum_ms / frames.len() as f64).max(1.0);
        let requested_speed = speed_multiplier.clamp(0.25, 4.0);
        // Hard <= 4.0 fps average ceiling -> avg_ms / effective_speed >= 250ms
        let max_safe_speed = (avg_ms / 250.0).max(0.25);
        let effective_speed = requested_speed.min(max_safe_speed);
        let cur_ms = frames[frame_idx % frames.len()].duration_ms as f64;
        (cur_ms / effective_speed).round().clamp(120.0, 3000.0) as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mood_tint_preserves_dark_outline_and_warms_interior() {
        let mut img = RgbaImage::new_transparent(4, 4);
        img.set_pixel(0, 0, [20, 24, 40, 255]); // dark outline
        img.set_pixel(1, 1, [44, 218, 210, 255]); // cyan interior
        let tinted = apply_mood_tint(&img, MoodTintLevel::Hot);
        assert_eq!(tinted.get_pixel(0, 0), [20, 24, 40, 255]);
        assert!(tinted.get_pixel(1, 1)[0] > 100);
        assert!(tinted.get_pixel(1, 1)[2] < 210);
    }

    #[test]
    fn lazy_cache_only_builds_requested_combinations() {
        let mut states = HashMap::new();
        states.insert(
            "calm".to_string(),
            vec![
                (RgbaImage::new_transparent(16, 16), 1600),
                (RgbaImage::new_transparent(16, 16), 200),
            ],
        );
        let mut cache = LazyTrayCache::new(
            16,
            16,
            false,
            states,
            HashMap::new(),
            HashMap::new(),
            RgbaImage::new_transparent(16, 16),
        );
        assert_eq!(cache.cached_combo_count(), 0);
        let f1 = cache.get_or_composite("calm", MoodTintLevel::Normal, "builtin:mem_bar");
        assert_eq!(f1.len(), 2);
        assert_eq!(cache.cached_combo_count(), 1);
        // Repeated lookup reuses cache
        let _ = cache.get_or_composite("calm", MoodTintLevel::Normal, "builtin:mem_bar");
        assert_eq!(cache.cached_combo_count(), 1);
    }

    #[test]
    fn scheduler_caps_average_rate_at_4fps() {
        let frames = vec![
            TrayFrame {
                width: 16,
                height: 16,
                rgba: vec![],
                duration_ms: 1600,
            },
            TrayFrame {
                width: 16,
                height: 16,
                rgba: vec![],
                duration_ms: 200,
            },
        ];
        // avg_ms = 900; max_safe_speed = 900/250 = 3.6; even if requested=4.0, average >= 250ms
        let d0 = FrameScheduler::effective_delay_ms(&frames, 0, 4.0);
        let d1 = FrameScheduler::effective_delay_ms(&frames, 1, 4.0);
        assert!((d0 + d1) / 2 >= 250);

        let fast_frames = vec![TrayFrame {
            width: 16,
            height: 16,
            rgba: vec![],
            duration_ms: 250,
        }];
        let df = FrameScheduler::effective_delay_ms(&fast_frames, 0, 3.0);
        assert_eq!(df, 250);
    }
}
