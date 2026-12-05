use super::model::{TintCurveMode, TintPalette, TintStopDef};
use crate::compositor::RgbaImage;

pub fn parse_hex_rgb(hex: &str) -> Option<[f32; 3]> {
    let trimmed = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if trimmed.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&trimmed[0..2], 16).ok()? as f32;
    let g = u8::from_str_radix(&trimmed[2..4], 16).ok()? as f32;
    let b = u8::from_str_radix(&trimmed[4..6], 16).ok()? as f32;
    Some([r, g, b])
}

fn blend_tint_rgb(img: &RgbaImage, target_rgb: [f32; 3], strength: f32) -> RgbaImage {
    let s = strength.clamp(0.0, 1.0);
    if s <= 0.01 {
        return img.clone();
    }
    let mut out = img.rgba.clone();
    for px in out.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        if px[0] < 64 && px[1] < 64 && px[2] < 64 {
            continue;
        }
        let recolored = crate::compositor::blend_tint_pixel([px[0], px[1], px[2]], target_rgb, s);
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

/// Applies custom multi-stop tinting using either smooth linear interpolation or hard threshold
/// steps while strictly preserving dark outlines (`r < 64 && g < 64 && b < 64`).
pub fn apply_custom_tint_stops_with_mode(
    img: &RgbaImage,
    stops: &[TintStopDef],
    val: f64,
    mode: TintCurveMode,
) -> RgbaImage {
    let mut valid: Vec<(f64, [f32; 3], f32)> = stops
        .iter()
        .filter_map(|s| parse_hex_rgb(&s.color).map(|rgb| (s.value, rgb, s.strength.clamp(0.0, 1.0))))
        .collect();
    if valid.is_empty() {
        return img.clone();
    }
    valid.sort_by(|a, b| a.0.total_cmp(&b.0));

    let (target_rgb, strength) = if mode == TintCurveMode::Step {
        let chosen = valid
            .iter()
            .copied()
            .filter(|s| val >= s.0)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or(valid[0]);
        (chosen.1, chosen.2)
    } else if val <= valid[0].0 {
        (valid[0].1, valid[0].2)
    } else if val >= valid[valid.len() - 1].0 {
        let last = valid[valid.len() - 1];
        (last.1, last.2)
    } else {
        let mut chosen = (valid[0].1, valid[0].2);
        for pair in valid.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if val <= b.0 {
                let span = (b.0 - a.0).max(1e-9);
                let t = ((val - a.0) / span).clamp(0.0, 1.0) as f32;
                let rgb = [
                    a.1[0] + (b.1[0] - a.1[0]) * t,
                    a.1[1] + (b.1[1] - a.1[1]) * t,
                    a.1[2] + (b.1[2] - a.1[2]) * t,
                ];
                let st = a.2 + (b.2 - a.2) * t;
                chosen = (rgb, st);
                break;
            }
        }
        chosen
    };

    blend_tint_rgb(img, target_rgb, strength)
}

/// Applies smooth multi-stop custom color gradient tinting for a metric value while
/// strictly preserving dark outlines (`r < 64 && g < 64 && b < 64`).
pub fn apply_custom_tint_stops(img: &RgbaImage, stops: &[TintStopDef], val: f64) -> RgbaImage {
    apply_custom_tint_stops_with_mode(img, stops, val, TintCurveMode::Linear)
}

/// Applies smooth procedural palette tinting to non-dark interior pixels while strictly
/// preserving dark outlines (`r < 64 && g < 64 && b < 64`).
pub fn apply_palette_tint(img: &RgbaImage, palette: TintPalette, ratio: f32) -> RgbaImage {
    let r = ratio.clamp(0.0, 1.0);
    if palette == TintPalette::None || palette == TintPalette::Custom || r <= 0.01 {
        return img.clone();
    }

    let (target_rgb, max_strength): ([f32; 3], f32) = match palette {
        TintPalette::None | TintPalette::Custom => return img.clone(),
        TintPalette::Thermal => {
            if r < 0.5 {
                let t = r * 2.0;
                ([255.0, 175.0 - 45.0 * t, 64.0 - 20.0 * t], 0.36 * t)
            } else {
                let t = (r - 0.5) * 2.0;
                ([255.0, 130.0 - 74.0 * t, 44.0], 0.24 + 0.34 * t)
            }
        }
        TintPalette::CoolBlue => ([72.0, 184.0, 255.0], 0.45 * r),
        TintPalette::NeonPurple => ([202.0, 96.0, 255.0], 0.46 * r),
        TintPalette::AlertRed => ([255.0, 58.0, 54.0], 0.52 * r),
        TintPalette::EcoGreen => {
            if r < 0.65 {
                ([56.0, 218.0, 138.0], 0.34)
            } else {
                let t = (r - 0.65) / 0.35;
                ([56.0 + 194.0 * t, 218.0 - 140.0 * t, 138.0 - 90.0 * t], 0.38 + 0.16 * t)
            }
        }
    };

    blend_tint_rgb(img, target_rgb, max_strength)
}

