use crate::bindings::{FillStyle, MoodTintLevel};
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

fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    if (max - min).abs() < 1e-6 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let mut h = if (max - r).abs() < 1e-6 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-6 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h /= 6.0;
    (h, s, l)
}

fn hue_to_rgb(p: f32, q: f32, mut t: f32) -> f32 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        return p + (q - p) * 6.0 * t;
    }
    if t < 0.5 {
        return q;
    }
    if t < 2.0 / 3.0 {
        return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
    }
    p
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    if s <= 1e-6 {
        let v = (l * 255.0).clamp(0.0, 255.0);
        return [v, v, v];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    [
        (hue_to_rgb(p, q, h + 1.0 / 3.0) * 255.0).clamp(0.0, 255.0),
        (hue_to_rgb(p, q, h) * 255.0).clamp(0.0, 255.0),
        (hue_to_rgb(p, q, h - 1.0 / 3.0) * 255.0).clamp(0.0, 255.0),
    ]
}

/// Recolors an opaque interior RGB pixel toward `target_rgb` (`0.0..=255.0`) using
/// luminance-preserving HSL colorization so chromatic sprites do not turn muddy or greenish.
pub fn blend_tint_pixel(px: [u8; 3], target_rgb: [f32; 3], strength: f32) -> [u8; 3] {
    let s = strength.clamp(0.0, 1.0);
    if s <= 0.01 {
        return px;
    }
    let (_, _, src_l) = rgb_to_hsl(
        px[0] as f32 / 255.0,
        px[1] as f32 / 255.0,
        px[2] as f32 / 255.0,
    );
    let (tgt_h, tgt_s, tgt_l) = rgb_to_hsl(
        target_rgb[0] / 255.0,
        target_rgb[1] / 255.0,
        target_rgb[2] / 255.0,
    );
    let col_l = (src_l * 0.65 + tgt_l * 0.35).clamp(0.10, 0.94);
    let col = hsl_to_rgb(tgt_h, tgt_s, col_l);
    let lum = 0.299 * (px[0] as f32) + 0.587 * (px[1] as f32) + 0.114 * (px[2] as f32);
    let desat_w = (s * 1.6).min(1.0);
    let tint_w = s.powf(0.78);
    let mut out = [0u8; 3];
    for c in 0..3 {
        let base = (px[c] as f32) * (1.0 - desat_w) + lum * desat_w;
        let mixed = base * (1.0 - tint_w) + col[c] * tint_w;
        out[c] = mixed.round().clamp(0.0, 255.0) as u8;
    }
    out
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
        let recolored = blend_tint_pixel([px[0], px[1], px[2]], target_rgb, alpha_blend);
        px[0] = recolored[0];
        px[1] = recolored[1];
        px[2] = recolored[2];
    }
    RgbaImage {
        width: img.width,
        height: img.height,
        rgba: out,
    }
}

/// Applies procedural custom-color tinting to opaque interior pixels while strictly preserving
/// dark silhouette outlines (`r < 64 && g < 64 && b < 64`).
pub fn apply_custom_tint_rgb(img: &RgbaImage, hex: &str, strength: f32) -> RgbaImage {
    let s = strength.clamp(0.0, 1.0);
    if s <= 0.01 {
        return img.clone();
    }
    let rgb = parse_hex_rgb(hex);
    let target_rgb = [rgb[0] as f32, rgb[1] as f32, rgb[2] as f32];
    let mut out = img.rgba.clone();
    for px in out.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        if px[0] < 64 && px[1] < 64 && px[2] < 64 {
            continue;
        }
        let recolored = blend_tint_pixel([px[0], px[1], px[2]], target_rgb, s);
        px[0] = recolored[0];
        px[1] = recolored[1];
        px[2] = recolored[2];
    }
    RgbaImage {
        width: img.width,
        height: img.height,
        rgba: out,
    }
}

/// Parses `#RRGGBB` or `#RGB` hex color into RGB bytes, falling back to `#36d7cf`.
pub fn parse_hex_rgb(hex: &str) -> [u8; 3] {
    let trimmed = hex.trim().trim_start_matches('#');
    if trimmed.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&trimmed[0..2], 16),
            u8::from_str_radix(&trimmed[2..4], 16),
            u8::from_str_radix(&trimmed[4..6], 16),
        ) {
            return [r, g, b];
        }
    } else if trimmed.len() == 3 {
        let bytes = trimmed.as_bytes();
        let hex_dup = |b: u8| -> Option<u8> {
            let binding = [b, b];
            let s = std::str::from_utf8(&binding).ok()?;
            u8::from_str_radix(s, 16).ok()
        };
        if let (Some(r), Some(g), Some(b)) = (hex_dup(bytes[0]), hex_dup(bytes[1]), hex_dup(bytes[2]))
        {
            return [r, g, b];
        }
    }
    [54, 215, 207]
}

/// Normalizes a color string into lowercase `#rrggbb` format.
pub fn normalize_hex_color(hex: &str) -> String {
    let [r, g, b] = parse_hex_rgb(hex);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Applies Channel 3 single-color water fill with animated wave crest either behind the character
/// (`Backdrop`, pure water) or inside the character's hollow interior (`Body`, preserving dark outlines & face pixels).
pub fn apply_tray_fill_animated(
    img: &RgbaImage,
    style: FillStyle,
    fill_level: u8,
    fill_color: &str,
    wave_phase: usize,
) -> RgbaImage {
    if style == FillStyle::None || img.width == 0 || img.height == 0 {
        return img.clone();
    }

    let level = fill_level.min(8);
    let w = img.width;
    let h = img.height;
    let water_rows = (h * level as u32) / 8;
    let surface_y = h.saturating_sub(water_rows);
    let rgb = parse_hex_rgb(fill_color);
    let surface_rgb = [
        rgb[0].saturating_add(48),
        rgb[1].saturating_add(48),
        rgb[2].saturating_add(48),
    ];
    let sparkle_rgb = [
        rgb[0].saturating_add(85),
        rgb[1].saturating_add(85),
        rgb[2].saturating_add(85),
    ];

    let period = (w / 2).max(4);
    let step = (period / 4).max(1);
    let phase_shift = ((wave_phase as u32) * step) % period;
    let col_surface = |x: u32| -> (u32, bool) {
        if level == 0 {
            return (h, false);
        }
        let wave_pos = (x + phase_shift) % period;
        if level >= 8 {
            return (0, wave_pos == 0);
        }
        let dy = if wave_pos < period / 2 { 0 } else { 1 };
        let col_y = (surface_y + dy).min(h - 1);
        let is_sparkle = wave_pos == (period / 4);
        (col_y, is_sparkle)
    };

    match style {
        FillStyle::None => img.clone(),
        FillStyle::Backdrop => {
            if water_rows == 0 {
                return img.clone();
            }
            let in_soft_water_mask = |x: u32, y: u32| -> bool {
                let dx = x.min(w - 1 - x);
                let dy = y.min(h - 1 - y);
                if w <= 18 {
                    !(dx == 0 && dy == 0)
                } else {
                    dx + dy >= 2
                }
            };
            let mut water = RgbaImage::new_transparent(w, h);
            for x in 0..w {
                let (col_y, is_sparkle) = col_surface(x);
                for y in col_y..h {
                    if !in_soft_water_mask(x, y) {
                        continue;
                    }
                    let px = if y == col_y {
                        let s = if is_sparkle { sparkle_rgb } else { surface_rgb };
                        let a = if is_sparkle { 250 } else { 238 };
                        [s[0], s[1], s[2], a]
                    } else {
                        let shade = if y + 2 >= h { 14u8 } else { 0u8 };
                        [
                            rgb[0].saturating_sub(shade),
                            rgb[1].saturating_sub(shade),
                            rgb[2].saturating_sub(shade),
                            160,
                        ]
                    };
                    water.set_pixel(x, y, px);
                }
            }
            blend_source_over(&water, img)
        }
        FillStyle::Body => {
            let mut out = img.rgba.clone();
            let is_dark_or_empty = |nx: i32, ny: i32| -> bool {
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    return true;
                }
                let nidx = ((ny as u32 * w + nx as u32) * 4) as usize;
                let na = img.rgba[nidx + 3];
                na == 0
                    || (img.rgba[nidx] < 64 && img.rgba[nidx + 1] < 64 && img.rgba[nidx + 2] < 64)
            };
            for x in 0..w {
                let (col_y, is_sparkle) = col_surface(x);
                for y in 0..h {
                    let idx = ((y * w + x) * 4) as usize;
                    let alpha = out[idx + 3];
                    if alpha == 0 {
                        continue;
                    }
                    // Preserve 1px dark silhouette outlines & dark eyes/mouth untouched.
                    if out[idx] < 64 && out[idx + 1] < 64 && out[idx + 2] < 64 {
                        continue;
                    }
                    if water_rows > 0 && y == col_y {
                        let s = if is_sparkle { sparkle_rgb } else { surface_rgb };
                        out[idx] = s[0];
                        out[idx + 1] = s[1];
                        out[idx + 2] = s[2];
                    } else if water_rows > 0 && y > col_y {
                        for c in 0..3 {
                            let mixed = rgb[c] as f32 * 0.85 + out[idx + c] as f32 * 0.15;
                            out[idx + c] = mixed.round().clamp(0.0, 255.0) as u8;
                        }
                    } else {
                        let xi = x as i32;
                        let yi = y as i32;
                        let is_inner_rim = is_dark_or_empty(xi - 1, yi)
                            || is_dark_or_empty(xi + 1, yi)
                            || is_dark_or_empty(xi, yi - 1)
                            || is_dark_or_empty(xi, yi + 1);
                        if is_inner_rim {
                            // Crisp frosted silver-white inner rim visible on both dark & light taskbars
                            let rim = [214.0f32, 228.0, 246.0];
                            for c in 0..3 {
                                let mixed = rim[c] * 0.75 + out[idx + c] as f32 * 0.25;
                                out[idx + c] = mixed.round().clamp(0.0, 255.0) as u8;
                            }
                            out[idx + 3] =
                                ((alpha as f32) * 0.85).round().clamp(160.0, 230.0) as u8;
                        } else {
                            // Translucent cool frosted hollow cavity
                            let cavity = [132.0f32, 152.0, 184.0];
                            for c in 0..3 {
                                let mixed = cavity[c] * 0.55 + out[idx + c] as f32 * 0.45;
                                out[idx + c] = mixed.round().clamp(0.0, 255.0) as u8;
                            }
                            out[idx + 3] =
                                ((alpha as f32) * 0.38).round().clamp(56.0, 120.0) as u8;
                        }
                    }
                }
            }
            RgbaImage {
                width: w,
                height: h,
                rgba: out,
            }
        }
    }
}

/// Applies Channel 3 single-color water fill (static phase 0 convenience wrapper).
pub fn apply_tray_fill(
    img: &RgbaImage,
    style: FillStyle,
    fill_level: u8,
    fill_color: &str,
) -> RgbaImage {
    apply_tray_fill_animated(img, style, fill_level, fill_color, 0)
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

/// Pseudo state: body not drawn (only the fill gauge, if any, is composited).
pub const STATE_HIDDEN: &str = "__hidden__";
/// Pseudo state prefix: `__static__:<state>` freezes that state on its first frame.
pub const STATE_STATIC_PREFIX: &str = "__static__:";

pub struct LazyTrayCache {
    target_px: u32,
    raw_states: HashMap<String, Vec<(RgbaImage, u32)>>,
    cache: HashMap<(String, MoodTintLevel, String, u8, FillStyle, u8, String), Vec<TrayFrame>>,
    fallback_frames: Vec<TrayFrame>,
}

impl LazyTrayCache {
    pub fn new(
        target_px: u32,
        _src_size: u32,
        needs_pad: bool,
        raw_states: HashMap<String, Vec<(RgbaImage, u32)>>,
        _raw_props: HashMap<String, Vec<RgbaImage>>,
        _prop_aliases: HashMap<String, String>,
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
            raw_states,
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

    pub fn get_or_composite(
        &mut self,
        state: &str,
        mood: MoodTintLevel,
        fill_style: FillStyle,
        fill_level: u8,
        fill_color: &str,
    ) -> &[TrayFrame] {
        self.get_or_composite_tinted(state, mood, None, 0, fill_style, fill_level, fill_color)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn get_or_composite_tinted(
        &mut self,
        state: &str,
        mood: MoodTintLevel,
        tint_color: Option<&str>,
        tint_strength_pct: u8,
        fill_style: FillStyle,
        fill_level: u8,
        fill_color: &str,
    ) -> &[TrayFrame] {
        let clamped_level = if fill_style == FillStyle::None {
            0
        } else {
            fill_level.min(8)
        };
        let norm_color = if fill_style == FillStyle::None {
            String::new()
        } else {
            normalize_hex_color(fill_color)
        };
        let (custom_hex, custom_pct) = if let Some(hex) = tint_color.filter(|_| tint_strength_pct > 0) {
            (normalize_hex_color(hex), tint_strength_pct.min(100))
        } else {
            (String::new(), 0)
        };
        let key = (
            state.to_string(),
            mood,
            custom_hex.clone(),
            custom_pct,
            fill_style,
            clamped_level,
            norm_color.clone(),
        );
        if !self.cache.contains_key(&key) {
            let built = self.build_combo(
                state,
                mood,
                &custom_hex,
                custom_pct,
                fill_style,
                clamped_level,
                &norm_color,
            );
            self.cache.insert(key.clone(), built);
        }
        self.cache
            .get(&key)
            .map(Vec::as_slice)
            .unwrap_or(&self.fallback_frames)
    }

    #[allow(clippy::too_many_arguments)]
    fn build_combo(
        &self,
        state: &str,
        mood: MoodTintLevel,
        custom_tint_hex: &str,
        custom_tint_pct: u8,
        fill_style: FillStyle,
        fill_level: u8,
        fill_color: &str,
    ) -> Vec<TrayFrame> {
        let owned_base: Vec<(RgbaImage, u32)>;
        let base_frames: &Vec<(RgbaImage, u32)> = if state == STATE_HIDDEN {
            owned_base = vec![(RgbaImage::new_transparent(self.target_px, self.target_px), 500)];
            &owned_base
        } else if let Some(inner) = state.strip_prefix(STATE_STATIC_PREFIX) {
            let Some(frames) = self.resolve_state_frames(inner) else {
                return self.fallback_frames.clone();
            };
            owned_base = frames.iter().take(1).cloned().collect();
            &owned_base
        } else {
            let Some(frames) = self.resolve_state_frames(state) else {
                return self.fallback_frames.clone();
            };
            frames
        };
        if base_frames.is_empty() {
            return self.fallback_frames.clone();
        }

        let has_water_wave = fill_style != FillStyle::None && fill_level > 0;
        let total_frames = if has_water_wave {
            lcm_capped(base_frames.len(), 4, 12)
        } else {
            base_frames.len()
        };

        let mut out = Vec::with_capacity(total_frames);
        for idx in 0..total_frames {
            let (ref raw_base, raw_ms) = base_frames[idx % base_frames.len()];
            let scaled =
                if raw_base.width != self.target_px || raw_base.height != self.target_px {
                    scale_nearest(raw_base, self.target_px)
                } else {
                    raw_base.clone()
                };
            let tinted = if !custom_tint_hex.is_empty() && custom_tint_pct > 0 {
                apply_custom_tint_rgb(&scaled, custom_tint_hex, custom_tint_pct as f32 / 100.0)
            } else if state == "hot" && mood == MoodTintLevel::Hot {
                // Avoid double-reddening frames that are already dedicated hot assets.
                scaled
            } else {
                apply_mood_tint(&scaled, mood)
            };
            let final_img = apply_tray_fill_animated(
                &tinted,
                fill_style,
                fill_level,
                fill_color,
                if has_water_wave { idx % 4 } else { 0 },
            );
            let duration_ms = if has_water_wave {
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

/// Applies the tray overlays to a composed tray body: mood tint (or custom tint) and the
/// animated fill gauge. `wave_phase` selects the water-wave frame (0..4).
#[allow(clippy::too_many_arguments)]
pub fn tint_and_fill_body(
    body: &RgbaImage,
    mood: MoodTintLevel,
    custom_tint_hex: Option<&str>,
    custom_tint_pct: u8,
    fill_style: FillStyle,
    fill_level: u8,
    fill_color: &str,
    wave_phase: usize,
) -> RgbaImage {
    let level = if fill_style == FillStyle::None { 0 } else { fill_level.min(8) };
    let color = normalize_hex_color(fill_color);
    let tinted = match custom_tint_hex.filter(|_| custom_tint_pct > 0) {
        Some(hex) => apply_custom_tint_rgb(body, &normalize_hex_color(hex), custom_tint_pct.min(100) as f32 / 100.0),
        None => apply_mood_tint(body, mood),
    };
    apply_tray_fill_animated(&tinted, fill_style, level, &color, if level > 0 { wave_phase % 4 } else { 0 })
}

/// Minimum time between two tray icon updates (the 10 fps anti-flicker ceiling).
pub const TRAY_REFRESH_INTERVAL_MS: u64 = 100;

/// Time-based tray frame selection, mirroring how the desktop scene picks frames:
/// the animation phase advances by `elapsed * fps` frames, so `fps` is real frames per second.
/// When `fps` is higher than the tray refresh rate, the frames in between are skipped and the
/// rotation speed stays correct.
#[derive(Debug, Clone, Default)]
pub struct TrayFrameClock {
    phase: f64,
}

impl TrayFrameClock {
    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    /// Frame index for the current phase in a loop of `len` frames.
    pub fn index(&self, len: usize) -> usize {
        if len <= 1 {
            0
        } else {
            (self.phase as usize) % len
        }
    }

    /// Advances the phase by `dt_ms` at `fps` frames per second and returns the new frame index.
    /// A non-positive `fps` freezes the animation on its current frame.
    pub fn advance(&mut self, dt_ms: f64, fps: f64, len: usize) -> usize {
        if len <= 1 {
            self.phase = 0.0;
            return 0;
        }
        if fps > 0.0 && dt_ms > 0.0 {
            self.phase = (self.phase + dt_ms / 1000.0 * fps) % len as f64;
        } else {
            self.phase %= len as f64;
        }
        self.index(len)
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
    fn backdrop_fill_keeps_pure_water_color_and_character_mood_independent_and_waves() {
        let mut img = RgbaImage::new_transparent(16, 16);
        img.set_pixel(8, 12, [44, 218, 210, 255]); // opaque interior inside water region
        let tinted = apply_mood_tint(&img, MoodTintLevel::Hot);
        let out0 = apply_tray_fill_animated(&tinted, FillStyle::Backdrop, 4, "#36d7cf", 0);
        let out2 = apply_tray_fill_animated(&tinted, FillStyle::Backdrop, 4, "#36d7cf", 2);
        // Pixel (0, 12) has no character -> translucent backdrop water in #36d7cf
        let bg = out0.get_pixel(0, 12);
        assert_eq!(bg[3], 160);
        assert_eq!([bg[0], bg[1], bg[2]], [54, 215, 207]);
        // Outermost corner (0, 15) is beveled transparent so backdrop is soft rather than boxy
        assert_eq!(out0.get_pixel(0, 15)[3], 0);
        // Pixel (8, 12) has opaque hot-tinted character on top -> stays warm red
        let fg = out0.get_pixel(8, 12);
        assert!(fg[0] > 100);
        assert!(fg[2] < 210);
        // Animated wave shifts surface height between phase 0 and phase 2
        assert_ne!(out0.get_pixel(0, 8), out2.get_pixel(0, 8));
    }

    #[test]
    fn body_fill_preserves_dark_outline_and_creates_hollow_upper_cavity() {
        let mut img = RgbaImage::new_transparent(16, 16);
        for y in 2..=13 {
            for x in 3..=11 {
                let is_outline = x == 3 || x == 11 || y == 2 || y == 13;
                img.set_pixel(
                    x,
                    y,
                    if is_outline {
                        [20, 24, 40, 255]
                    } else {
                        [44, 218, 210, 255]
                    },
                );
            }
        }
        let out = apply_tray_fill(&img, FillStyle::Body, 4, "#a78bfa");
        // Dark outline preserved verbatim
        assert_eq!(out.get_pixel(3, 4), [20, 24, 40, 255]);
        // Inner rim next to outline above water is bright frosted silver-white
        let rim = out.get_pixel(4, 4);
        assert!(rim[0] > 140 && rim[3] >= 160, "expected bright rim, got {rim:?}");
        // Deeper interior above water is translucent hollow glass
        let cavity = out.get_pixel(7, 5);
        assert!(cavity[3] < 140, "expected translucent cavity, got {cavity:?}");
        // Filled interior below water uses single user color #a78bfa
        let filled = out.get_pixel(7, 11);
        assert_eq!(filled[3], 255);
        assert!(filled[0] > 140 && filled[2] > 230);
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
            20,
            24,
            false,
            states,
            HashMap::new(),
            HashMap::new(),
            RgbaImage::new_transparent(16, 16),
        );
        assert_eq!(cache.cached_combo_count(), 0);
        let f1 = cache.get_or_composite("calm", MoodTintLevel::Normal, FillStyle::Backdrop, 4, "#36D7CF");
        assert_eq!(f1.len(), 4);
        assert_eq!(f1[0].width, 20);
        assert_eq!(f1[0].height, 20);
        assert!(f1.iter().all(|f| f.duration_ms <= 500));
        assert_eq!(cache.cached_combo_count(), 1);
        // Repeated lookup with lowercase equivalent hex reuses cache
        let _ = cache.get_or_composite("calm", MoodTintLevel::Normal, FillStyle::Backdrop, 4, "#36d7cf");
        assert_eq!(cache.cached_combo_count(), 1);
    }

    #[test]
    fn tray_clock_selects_frame_from_elapsed_time() {
        // 6 frames at 2 fps: 1.25 s elapsed -> frame 2.
        let mut clock = TrayFrameClock::default();
        let mut idx = 0;
        for _ in 0..25 {
            idx = clock.advance(50.0, 2.0, 6);
        }
        assert_eq!(idx, 2);
        // Wraps around after a full rotation (3 s).
        let mut clock = TrayFrameClock::default();
        assert_eq!(clock.advance(3000.0, 2.0, 6), 0);
        assert_eq!(clock.advance(1250.0, 2.0, 6), 2);
    }

    #[test]
    fn tray_clock_skips_frames_when_fps_exceeds_refresh_rate() {
        // 20 fps sampled at the 100 ms refresh interval -> two frames per tick.
        let mut clock = TrayFrameClock::default();
        let dt = TRAY_REFRESH_INTERVAL_MS as f64;
        let seq: Vec<usize> = (0..4).map(|_| clock.advance(dt, 20.0, 6)).collect();
        assert_eq!(seq, vec![2, 4, 0, 2]);
    }

    #[test]
    fn tray_clock_is_stable_below_frame_rate_and_freezes_at_zero_fps() {
        let mut clock = TrayFrameClock::default();
        let dt = TRAY_REFRESH_INTERVAL_MS as f64;
        // 1.4 fps: the frame changes roughly every 714 ms, not on every tick.
        let seq: Vec<usize> = (0..70).map(|_| clock.advance(dt, 1.4, 6)).collect();
        let changes = seq.windows(2).filter(|w| w[0] != w[1]).count();
        assert!((8..=11).contains(&changes), "changes = {changes}");
        let mut frozen = TrayFrameClock::default();
        assert_eq!(frozen.advance(5000.0, 0.0, 6), 0);
    }

    #[test]
    fn tray_rotation_period_matches_scene_with_half_the_frames_and_fps() {
        // Scene: 12 frames at fps f; tray: 6 frames at f / 2. Both rotate in 12 / f seconds.
        for f in [2.8_f64, 5.0, 7.2, 10.0] {
            let scene_period_ms = 12.0 / f * 1000.0;
            let mut clock = TrayFrameClock::default();
            // Stop just short of the period to avoid float wrap ambiguity, then cross it.
            let before = clock.advance(scene_period_ms - 1.0, f / 2.0, 6);
            assert_eq!(before, 5, "at {f} fps");
            assert_eq!(clock.advance(2.0, f / 2.0, 6), 0, "at {f} fps");
            let half = clock.advance(scene_period_ms / 2.0, f / 2.0, 6);
            assert_eq!(half, 3, "at {f} fps");
        }
    }

    #[test]
    fn custom_tint_rgb_preserves_dark_outline_and_tints_interior() {
        let mut img = RgbaImage::new_transparent(4, 4);
        img.set_pixel(0, 0, [20, 20, 30, 255]); // dark outline
        img.set_pixel(1, 1, [200, 200, 200, 255]); // bright interior
        let out = apply_custom_tint_rgb(&img, "#0080ff", 0.5);
        assert_eq!(out.get_pixel(0, 0), [20, 20, 30, 255]);
        let p = out.get_pixel(1, 1);
        assert!(p[2] > 200 && p[2] > p[1] && p[1] > p[0], "expected clean blue tint, got {p:?}");
    }

    #[test]
    fn custom_tint_rgb_recolors_cyan_to_clean_yellow_and_red_preserving_shading() {
        let mut img = RgbaImage::new_transparent(4, 1);
        img.set_pixel(0, 0, [20, 24, 38, 255]); // outline
        img.set_pixel(1, 0, [24, 158, 170, 255]); // cyan shadow
        img.set_pixel(2, 0, [52, 224, 214, 255]); // cyan body
        img.set_pixel(3, 0, [182, 255, 250, 255]); // cyan highlight

        let yellow = apply_custom_tint_rgb(&img, "#ffbe26", 0.55);
        assert_eq!(yellow.get_pixel(0, 0), [20, 24, 38, 255]);
        let ys = yellow.get_pixel(1, 0);
        let yb = yellow.get_pixel(2, 0);
        let yh = yellow.get_pixel(3, 0);
        assert!(yb[0] > yb[1] && yb[1] > yb[2], "expected warm yellow body (not green), got {yb:?}");
        assert!(yh[0] > yb[0] && yb[0] > ys[0], "expected shading preserved: {ys:?} < {yb:?} < {yh:?}");

        let red = apply_custom_tint_rgb(&img, "#ff4430", 0.55);
        assert_eq!(red.get_pixel(0, 0), [20, 24, 38, 255]);
        let rb = red.get_pixel(2, 0);
        assert!(rb[0] > 200 && (rb[0] as i32 - rb[1] as i32) > 90, "expected clean red, got {rb:?}");
    }
}
