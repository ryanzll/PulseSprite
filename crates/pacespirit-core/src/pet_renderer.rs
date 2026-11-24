use crate::bindings::BindingProfile;
use crate::compositor::RgbaImage;
use pacespirit_telemetry::TelemetrySnapshot;

#[derive(Debug, Clone, PartialEq)]
pub struct PetMetricChip {
    pub key: String,
    pub label: String,
    pub value_text: String,
    pub ratio: f32,
    pub alert: bool,
}

#[derive(Debug, Clone)]
pub struct PetRenderOptions {
    pub sprite_px: u32,
    pub dpi: u32,
    pub show_metrics: bool,
    pub is_alert: bool,
    pub is_hot: bool,
    pub alert_label: Option<String>,
}

impl Default for PetRenderOptions {
    fn default() -> Self {
        Self {
            sprite_px: 64,
            dpi: 96,
            show_metrics: true,
            is_alert: false,
            is_hot: false,
            alert_label: None,
        }
    }
}

fn metric_short_tag(key: &str) -> &'static str {
    match key {
        "cpu.usage" => "CPU",
        "mem.usage" => "MEM",
        "gpu.usage" => "GPU",
        "disk.usage" => "DSK",
        "net.speed" => "NET",
        "temp.cpu" => "TMP",
        "temp.gpu" => "GT",
        "fan.rpm" => "FAN",
        "battery.level" => "BAT",
        _ => "SYS",
    }
}

fn format_compact_value(key: &str, value: f64) -> String {
    match key {
        "temp.cpu" | "temp.gpu" => format!("{}C", value.round().clamp(0.0, 999.0) as u32),
        "fan.rpm" => {
            if value >= 1000.0 {
                format!("{:.1}K", value / 1000.0)
            } else {
                format!("{}", value.round().max(0.0) as u32)
            }
        }
        "net.speed" => {
            if value >= 100.0 {
                format!("{}M", value.round() as u32)
            } else if value >= 10.0 {
                format!("{:.0}M", value)
            } else {
                format!("{:.1}M", value.max(0.0))
            }
        }
        _ => format!("{}%", value.round().clamp(0.0, 100.0) as u32),
    }
}

/// Picks up to 4 live available hardware metrics for simultaneous display below the floating spirit.
pub fn select_pet_metrics(
    snapshot: Option<&TelemetrySnapshot>,
    profile: &BindingProfile,
    active_alert_id: Option<&str>,
) -> Vec<PetMetricChip> {
    let Some(snap) = snapshot else {
        return vec![
            PetMetricChip {
                key: "cpu.usage".to_string(),
                label: "CPU".to_string(),
                value_text: "--".to_string(),
                ratio: 0.0,
                alert: false,
            },
            PetMetricChip {
                key: "mem.usage".to_string(),
                label: "MEM".to_string(),
                value_text: "--".to_string(),
                ratio: 0.0,
                alert: false,
            },
        ];
    };

    let mut ordered_keys: Vec<String> = Vec::new();
    if let Some(alert_id) = active_alert_id {
        if let Some(rule) = profile.alerts.iter().find(|a| a.id == alert_id) {
            ordered_keys.push(rule.metric.clone());
            if let Some(fb) = &rule.fallback {
                ordered_keys.push(fb.clone());
            }
        }
    }
    ordered_keys.push(profile.tray_bindings.body_anim.metric.clone());
    if profile.tray_bindings.held_prop.enabled {
        ordered_keys.push(profile.tray_bindings.held_prop.metric.clone());
    }
    for std_key in [
        "cpu.usage",
        "mem.usage",
        "gpu.usage",
        "temp.cpu",
        "temp.gpu",
        "disk.usage",
        "net.speed",
        "fan.rpm",
        "battery.level",
    ] {
        ordered_keys.push(std_key.to_string());
    }

    let mut chips = Vec::with_capacity(4);
    let mut seen = Vec::with_capacity(4);

    for key in ordered_keys {
        if chips.len() >= 4 || seen.iter().any(|k| k == &key) {
            continue;
        }
        let Some(reading) = snap.metrics.get(&key) else {
            continue;
        };
        if !reading.available {
            continue;
        }
        seen.push(key.clone());
        let ratio = (reading.ratio as f32).clamp(0.0, 1.0);
        let is_alert = ratio >= 0.85
            || (key.starts_with("temp.") && reading.value >= 80.0);
        chips.push(PetMetricChip {
            key: key.clone(),
            label: metric_short_tag(&key).to_string(),
            value_text: format_compact_value(&key, reading.value),
            ratio,
            alert: is_alert,
        });
    }

    chips
}

/// Converts straight-alpha RGBA image into premultiplied BGRA byte buffer required by Win32 UpdateLayeredWindow.
pub fn rgba_to_premultiplied_bgra(img: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::with_capacity(img.rgba.len());
    for px in img.rgba.chunks_exact(4) {
        let a = px[3] as u32;
        if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            out.extend_from_slice(&[px[2], px[1], px[0], 255]);
        } else {
            let r = ((px[0] as u32 * a) + 127) / 255;
            let g = ((px[1] as u32 * a) + 127) / 255;
            let b = ((px[2] as u32 * a) + 127) / 255;
            out.extend_from_slice(&[b as u8, g as u8, r as u8, a as u8]);
        }
    }
    out
}

fn blend_pixel_over(img: &mut RgbaImage, x: i32, y: i32, src: [u8; 4]) {
    if x < 0 || y < 0 || x >= img.width as i32 || y >= img.height as i32 || src[3] == 0 {
        return;
    }
    let ux = x as u32;
    let uy = y as u32;
    if src[3] == 255 {
        img.set_pixel(ux, uy, src);
        return;
    }
    let dst = img.get_pixel(ux, uy);
    let sa = src[3] as f32 / 255.0;
    let da = dst[3] as f32 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.0 {
        img.set_pixel(ux, uy, [0, 0, 0, 0]);
        return;
    }
    let mut out = [0u8; 4];
    for c in 0..3 {
        let mixed = (src[c] as f32 * sa + dst[c] as f32 * da * (1.0 - sa)) / out_a;
        out[c] = mixed.round().clamp(0.0, 255.0) as u8;
    }
    out[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
    img.set_pixel(ux, uy, out);
}

fn blit_sprite_over(dst: &mut RgbaImage, src: &RgbaImage, off_x: i32, off_y: i32) {
    for sy in 0..src.height {
        for sx in 0..src.width {
            let px = src.get_pixel(sx, sy);
            if px[3] > 0 {
                blend_pixel_over(dst, off_x + sx as i32, off_y + sy as i32, px);
            }
        }
    }
}

fn scale_nearest_rect(src: &RgbaImage, dst_w: u32, dst_h: u32) -> RgbaImage {
    if src.width == dst_w && src.height == dst_h {
        return src.clone();
    }
    let w = dst_w.max(1);
    let h = dst_h.max(1);
    let mut out = RgbaImage::new_transparent(w, h);
    for y in 0..h {
        let sy = (y * src.height) / h;
        for x in 0..w {
            let sx = (x * src.width) / w;
            out.set_pixel(x, y, src.get_pixel(sx, sy));
        }
    }
    out
}

fn draw_radial_halo(img: &mut RgbaImage, cx: f32, cy: f32, radius: f32, rgb: [u8; 3], peak_alpha: u8) {
    let r2 = radius * radius;
    let min_x = ((cx - radius).floor() as i32).max(0);
    let max_x = ((cx + radius).ceil() as i32).min(img.width as i32 - 1);
    let min_y = ((cy - radius).floor() as i32).max(0);
    let max_y = ((cy + radius).ceil() as i32).min(img.height as i32 - 1);
    for y in min_y..=max_y {
        let dy = y as f32 - cy;
        for x in min_x..=max_x {
            let dx = x as f32 - cx;
            let d2 = dx * dx + dy * dy;
            if d2 <= r2 {
                let falloff = 1.0 - (d2 / r2).sqrt();
                let a = ((falloff * falloff) * peak_alpha as f32).round().clamp(0.0, 255.0) as u8;
                if a > 0 {
                    blend_pixel_over(img, x, y, [rgb[0], rgb[1], rgb[2], a]);
                }
            }
        }
    }
}

fn draw_ground_shadow(img: &mut RgbaImage, cx: f32, cy: f32, rx: f32, ry: f32) {
    let min_x = ((cx - rx).floor() as i32).max(0);
    let max_x = ((cx + rx).ceil() as i32).min(img.width as i32 - 1);
    let min_y = ((cy - ry).floor() as i32).max(0);
    let max_y = ((cy + ry).ceil() as i32).min(img.height as i32 - 1);
    for y in min_y..=max_y {
        let ny = (y as f32 - cy) / ry;
        for x in min_x..=max_x {
            let nx = (x as f32 - cx) / rx;
            let dist = nx * nx + ny * ny;
            if dist <= 1.0 {
                let a = ((1.0 - dist) * 90.0).round().clamp(0.0, 255.0) as u8;
                blend_pixel_over(img, x, y, [8, 12, 20, a]);
            }
        }
    }
}

fn fill_rounded_rect(
    img: &mut RgbaImage,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    r: i32,
    fill: [u8; 4],
    border: Option<[u8; 4]>,
) {
    let radius = r.max(0).min(w / 2).min(h / 2);
    for py in 0..h {
        for px in 0..w {
            let dx = if px < radius {
                radius - px
            } else if px >= w - radius {
                px - (w - radius - 1)
            } else {
                0
            };
            let dy = if py < radius {
                radius - py
            } else if py >= h - radius {
                py - (h - radius - 1)
            } else {
                0
            };
            let in_corner = dx > 0 && dy > 0;
            let inside = if in_corner {
                dx * dx + dy * dy <= radius * radius
            } else {
                true
            };
            if !inside {
                continue;
            }
            let is_edge = px == 0
                || py == 0
                || px == w - 1
                || py == h - 1
                || (in_corner && (dx * dx + dy * dy) >= (radius - 1) * (radius - 1));
            if is_edge {
                if let Some(b_col) = border {
                    blend_pixel_over(img, x + px, y + py, b_col);
                    continue;
                }
            }
            blend_pixel_over(img, x + px, y + py, fill);
        }
    }
}

fn fill_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, color: [u8; 4]) {
    for py in 0..h {
        for px in 0..w {
            blend_pixel_over(img, x + px, y + py, color);
        }
    }
}

/// 5-row bitmap glyphs (width <= 4px, 5px tall) for razor-sharp UI labels without system font dependencies.
fn glyph_bits(ch: char) -> (u8, [u8; 5]) {
    match ch.to_ascii_uppercase() {
        '0' => (4, [0b0110, 0b1001, 0b1001, 0b1001, 0b0110]),
        '1' => (3, [0b010, 0b110, 0b010, 0b010, 0b111]),
        '2' => (4, [0b1110, 0b0001, 0b0110, 0b1000, 0b1111]),
        '3' => (4, [0b1110, 0b0001, 0b0110, 0b0001, 0b1110]),
        '4' => (4, [0b1001, 0b1001, 0b1111, 0b0001, 0b0001]),
        '5' => (4, [0b1111, 0b1000, 0b1110, 0b0001, 0b1110]),
        '6' => (4, [0b0111, 0b1000, 0b1110, 0b1001, 0b0110]),
        '7' => (4, [0b1111, 0b0001, 0b0010, 0b0100, 0b0100]),
        '8' => (4, [0b0110, 0b1001, 0b0110, 0b1001, 0b0110]),
        '9' => (4, [0b0110, 0b1001, 0b0111, 0b0001, 0b1110]),
        'A' => (4, [0b0110, 0b1001, 0b1111, 0b1001, 0b1001]),
        'B' => (4, [0b1110, 0b1001, 0b1110, 0b1001, 0b1110]),
        'C' => (4, [0b0111, 0b1000, 0b1000, 0b1000, 0b0111]),
        'D' => (4, [0b1110, 0b1001, 0b1001, 0b1001, 0b1110]),
        'E' => (4, [0b1111, 0b1000, 0b1110, 0b1000, 0b1111]),
        'F' => (4, [0b1111, 0b1000, 0b1110, 0b1000, 0b1000]),
        'G' => (4, [0b0111, 0b1000, 0b1011, 0b1001, 0b0111]),
        'H' => (4, [0b1001, 0b1001, 0b1111, 0b1001, 0b1001]),
        'I' => (3, [0b111, 0b010, 0b010, 0b010, 0b111]),
        'K' => (4, [0b1001, 0b1010, 0b1100, 0b1010, 0b1001]),
        'L' => (4, [0b1000, 0b1000, 0b1000, 0b1000, 0b1111]),
        'M' => (5, [0b10001, 0b11011, 0b10101, 0b10001, 0b10001]),
        'N' => (4, [0b1001, 0b1101, 0b1011, 0b1001, 0b1001]),
        'O' => (4, [0b0110, 0b1001, 0b1001, 0b1001, 0b0110]),
        'P' => (4, [0b1110, 0b1001, 0b1110, 0b1000, 0b1000]),
        'R' => (4, [0b1110, 0b1001, 0b1110, 0b1010, 0b1001]),
        'S' => (4, [0b0111, 0b1000, 0b0110, 0b0001, 0b1110]),
        'T' => (5, [0b11111, 0b00100, 0b00100, 0b00100, 0b00100]),
        'U' => (4, [0b1001, 0b1001, 0b1001, 0b1001, 0b0110]),
        'Y' => (5, [0b10001, 0b01010, 0b00100, 0b00100, 0b00100]),
        '%' => (5, [0b11001, 0b11010, 0b00100, 0b01011, 0b10011]),
        '.' => (1, [0b0, 0b0, 0b0, 0b0, 0b1]),
        ':' => (1, [0b0, 0b1, 0b0, 0b1, 0b0]),
        '-' => (3, [0b000, 0b000, 0b111, 0b000, 0b000]),
        '!' => (1, [0b1, 0b1, 0b1, 0b0, 0b1]),
        '/' => (3, [0b001, 0b001, 0b010, 0b100, 0b100]),
        ' ' => (2, [0, 0, 0, 0, 0]),
        _ => (3, [0b111, 0b001, 0b010, 0b000, 0b010]),
    }
}

pub fn measure_bitmap_text(text: &str, scale: i32) -> i32 {
    let mut w = 0;
    let mut first = true;
    for ch in text.chars() {
        let (gw, _) = glyph_bits(ch);
        if !first {
            w += scale;
        }
        w += gw as i32 * scale;
        first = false;
    }
    w
}

fn draw_bitmap_text(img: &mut RgbaImage, text: &str, start_x: i32, start_y: i32, scale: i32, color: [u8; 4]) {
    let mut cursor_x = start_x;
    for ch in text.chars() {
        let (gw, rows) = glyph_bits(ch);
        for (ry, row_bits) in rows.iter().enumerate() {
            for rx in 0..gw {
                let bit = (row_bits >> (gw - 1 - rx)) & 1;
                if bit == 1 {
                    fill_rect(
                        img,
                        cursor_x + rx as i32 * scale,
                        start_y + ry as i32 * scale,
                        scale,
                        scale,
                        color,
                    );
                }
            }
        }
        cursor_x += (gw as i32 + 1) * scale;
    }
}

/// Renders a square sprite into the floating corner spirit frame.
pub fn render_pet_frame(
    sprite: &RgbaImage,
    opts: &PetRenderOptions,
    chips: &[PetMetricChip],
) -> RgbaImage {
    render_pet_canvas(sprite, opts, chips)
}

/// Renders either a square sprite or a rectangular multi-layer transparent Scene (`width x height`)
/// with crisp nearest-neighbor scaling, optional warm/alert aura, ground shadow, and bottom 2x2 metrics pill.
pub fn render_pet_canvas(
    scene_img: &RgbaImage,
    opts: &PetRenderOptions,
    chips: &[PetMetricChip],
) -> RgbaImage {
    let dpi_scale = (opts.dpi as f32 / 96.0).max(1.0);
    let draw_h = ((opts.sprite_px.clamp(32, 128) as f32) * dpi_scale)
        .round()
        .clamp(40.0, 224.0) as i32;
    let aspect = (scene_img.width.max(1) as f32) / (scene_img.height.max(1) as f32);
    let draw_w = ((draw_h as f32) * aspect).round().clamp(40.0, 480.0) as i32;

    let ui_scale = if opts.dpi >= 144 { 2 } else { 1 };
    let pad = 6 * ui_scale;

    let visible_chips = if opts.show_metrics {
        &chips[..chips.len().min(4)]
    } else {
        &[]
    };

    let (pill_w, pill_h) = if !visible_chips.is_empty() {
        let cols = if visible_chips.len() == 1 { 1 } else { 2 };
        let rows = visible_chips.len().div_ceil(cols) as i32;
        let chip_w = 42 * ui_scale;
        let col_gap = 5 * ui_scale;
        let row_h = 10 * ui_scale;
        let row_gap = 4 * ui_scale;
        let inner_pad_x = 5 * ui_scale;
        let inner_pad_y = 4 * ui_scale;
        let pw = inner_pad_x * 2 + chip_w * cols as i32 + col_gap * (cols as i32 - 1);
        let ph = inner_pad_y * 2 + row_h * rows + row_gap * (rows - 1);
        (pw, ph)
    } else if opts.is_alert {
        let label = opts.alert_label.as_deref().unwrap_or("ALERT");
        let tw = measure_bitmap_text(label, ui_scale);
        ((tw + 14 * ui_scale).max(48 * ui_scale), 14 * ui_scale)
    } else {
        (0, 0)
    };

    let halo_pad = if opts.is_alert || opts.is_hot {
        6 * ui_scale
    } else {
        2 * ui_scale
    };
    let sprite_area_h = draw_h + halo_pad + 3 * ui_scale;
    let gap_sprite_pill = if pill_h > 0 { 3 * ui_scale } else { 0 };

    let total_w = (draw_w + pad * 2).max(pill_w + pad * 2) as u32;
    let total_h = (pad + sprite_area_h + gap_sprite_pill + pill_h + pad) as u32;

    let mut canvas = RgbaImage::new_transparent(total_w, total_h);
    let center_x = total_w as f32 / 2.0;

    // 1. Optional warm/alert aura behind sprite/scene
    if opts.is_alert || opts.is_hot {
        let rgb = if opts.is_alert {
            [255, 68, 56]
        } else {
            [255, 148, 54]
        };
        draw_radial_halo(
            &mut canvas,
            center_x,
            (pad + halo_pad) as f32 + draw_h as f32 * 0.52,
            (draw_w.max(draw_h) as f32) * 0.56,
            rgb,
            if opts.is_alert { 105 } else { 70 },
        );
    }

    // 2. Subtle ground shadow under character feet
    draw_ground_shadow(
        &mut canvas,
        center_x,
        (pad + halo_pad + draw_h) as f32,
        draw_w as f32 * 0.40,
        (4 * ui_scale) as f32,
    );

    // 3. Nearest-neighbor upscaled high-contrast sprite/scene
    let scaled_sprite = scale_nearest_rect(scene_img, draw_w as u32, draw_h as u32);
    let sprite_x = (total_w as i32 - draw_w) / 2;
    let sprite_y = pad + halo_pad;
    blit_sprite_over(&mut canvas, &scaled_sprite, sprite_x, sprite_y);

    // 4. Optional multi-state rounded HUD pill below sprite
    if !visible_chips.is_empty() {
        let pill_x = (total_w as i32 - pill_w) / 2;
        let pill_y = pad + sprite_area_h + gap_sprite_pill;
        let border = if opts.is_alert {
            [242, 100, 100, 235]
        } else {
            [54, 215, 207, 175]
        };
        fill_rounded_rect(
            &mut canvas,
            pill_x,
            pill_y,
            pill_w,
            pill_h,
            6 * ui_scale,
            [14, 20, 32, 224],
            Some(border),
        );

        let cols = if visible_chips.len() == 1 { 1 } else { 2 };
        let chip_w = 42 * ui_scale;
        let col_gap = 5 * ui_scale;
        let row_h = 10 * ui_scale;
        let row_gap = 4 * ui_scale;
        let inner_pad_x = 5 * ui_scale;
        let inner_pad_y = 4 * ui_scale;

        for (i, chip) in visible_chips.iter().enumerate() {
            let r_idx = (i / cols) as i32;
            let c_idx = (i % cols) as i32;
            let cx = pill_x + inner_pad_x + c_idx * (chip_w + col_gap);
            let cy = pill_y + inner_pad_y + r_idx * (row_h + row_gap);

            let lbl_color = [150, 174, 208, 255];
            let val_color = if chip.alert || chip.ratio >= 0.85 {
                [255, 118, 118, 255]
            } else if chip.ratio >= 0.60 {
                [250, 190, 72, 255]
            } else {
                [235, 244, 255, 255]
            };

            draw_bitmap_text(&mut canvas, &chip.label, cx, cy, ui_scale, lbl_color);
            let vw = measure_bitmap_text(&chip.value_text, ui_scale);
            draw_bitmap_text(&mut canvas, &chip.value_text, cx + chip_w - vw, cy, ui_scale, val_color);

            // Micro progress bar below tag+value
            let bar_y = cy + 7 * ui_scale;
            let bar_h = 2 * ui_scale;
            fill_rect(&mut canvas, cx, bar_y, chip_w, bar_h, [34, 48, 72, 220]);
            let fill_w = ((chip_w as f32) * chip.ratio.clamp(0.0, 1.0)).round() as i32;
            let bar_color = if chip.alert || chip.ratio >= 0.85 {
                [242, 100, 100, 255]
            } else if chip.ratio >= 0.60 {
                [245, 166, 35, 255]
            } else {
                [54, 215, 207, 255]
            };
            if fill_w > 0 {
                fill_rect(&mut canvas, cx, bar_y, fill_w.min(chip_w), bar_h, bar_color);
            }
        }
    } else if opts.is_alert {
        let pill_x = (total_w as i32 - pill_w) / 2;
        let pill_y = pad + sprite_area_h + gap_sprite_pill;
        let label = opts.alert_label.as_deref().unwrap_or("ALERT");
        fill_rounded_rect(
            &mut canvas,
            pill_x,
            pill_y,
            pill_w,
            pill_h,
            6 * ui_scale,
            [92, 24, 28, 232],
            Some([255, 110, 110, 245]),
        );
        let tw = measure_bitmap_text(label, ui_scale);
        draw_bitmap_text(
            &mut canvas,
            label,
            pill_x + (pill_w - tw) / 2,
            pill_y + 5 * ui_scale,
            ui_scale,
            [255, 236, 236, 255],
        );
    }

    canvas
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::preset_daily_balanced;
    use pacespirit_telemetry::RawTelemetrySample;

    #[test]
    fn premultiplied_bgra_swaps_channels_and_scales_rgb() {
        let mut img = RgbaImage::new_transparent(2, 1);
        img.set_pixel(0, 0, [200, 100, 50, 255]);
        img.set_pixel(1, 0, [200, 100, 50, 128]);
        let bgra = rgba_to_premultiplied_bgra(&img);
        assert_eq!(bgra[0..4], [50, 100, 200, 255]);
        assert_eq!(bgra[7], 128);
        assert!(bgra[6] >= 99 && bgra[6] <= 101); // 200 * 128 / 255
        assert!(bgra[5] >= 49 && bgra[5] <= 51);
    }

    #[test]
    fn selects_up_to_four_available_metrics_without_duplicates() {
        let raw = RawTelemetrySample {
            timestamp: 1,
            platform: "windows".into(),
            elevated: false,
            cpu_usage: Some((34.0, "test".into())),
            gpu_usage: Some((12.0, "test".into())),
            memory: Some((8192.0, 16384.0, 50.0, "test".into())),
            disk_usage: Some((15.0, "test".into())),
            disk_read_mbps: None,
            disk_write_mbps: None,
            net_rx_kbps: None,
            net_tx_kbps: None,
            net_total_mbps: None,
            battery: None,
            temperatures: vec![],
            temp_cpu_c: Some((62.0, "test".into())),
            temp_gpu_c: None,
            fans: vec![],
            fan_rpm: None,
            diagnostics: vec![],
        };
        let snap = TelemetrySnapshot::from_raw(raw);
        let chips = select_pet_metrics(Some(&snap), &preset_daily_balanced(), None);
        assert_eq!(chips.len(), 4);
        assert_eq!(chips[0].label, "CPU");
        assert_eq!(chips[1].label, "MEM");
        assert_eq!(chips[2].label, "GPU");
        assert_eq!(chips[3].label, "TMP");
        assert_eq!(chips[3].value_text, "62C");
    }

    #[test]
    fn renders_crisp_pet_frames_with_and_without_metrics() {
        let mut sprite = RgbaImage::new_transparent(32, 32);
        sprite.set_pixel(16, 16, [54, 215, 207, 255]);
        let chips = vec![
            PetMetricChip {
                key: "cpu.usage".into(),
                label: "CPU".into(),
                value_text: "25%".into(),
                ratio: 0.25,
                alert: false,
            },
            PetMetricChip {
                key: "mem.usage".into(),
                label: "MEM".into(),
                value_text: "88%".into(),
                ratio: 0.88,
                alert: true,
            },
        ];

        let with_hud = render_pet_frame(
            &sprite,
            &PetRenderOptions {
                sprite_px: 64,
                dpi: 96,
                show_metrics: true,
                ..Default::default()
            },
            &chips,
        );
        let sprite_only = render_pet_frame(
            &sprite,
            &PetRenderOptions {
                sprite_px: 64,
                dpi: 96,
                show_metrics: false,
                ..Default::default()
            },
            &chips,
        );
        assert!(with_hud.height > sprite_only.height);
        assert!(with_hud.rgba.iter().any(|&b| b != 0));
        assert!(sprite_only.rgba.iter().any(|&b| b != 0));
    }
}
