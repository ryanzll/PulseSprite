//! Multi-size sprite frames.
//!
//! An animation frame has one base image (`file`) and optionally several size variants
//! (`sizes: { "16": "frame_01_16.png", ... }`). For a requested pixel size the best variant is:
//!
//! 1. an exact match (side length == requested), used untouched;
//! 2. otherwise the smallest variant larger than requested, smooth-downscaled (box average with
//!    hard alpha cleanup, crisp at 16 px);
//! 3. otherwise (all smaller) the largest variant, upscaled with nearest-neighbor.

use crate::compositor::RgbaImage;
use std::collections::HashMap;

/// How a variant was matched to the requested size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeMatch {
    Exact,
    Downscale,
    Upscale,
}

/// Picks the variant for `requested` from the side lengths of the available variants.
/// Returns the index into `sides` and how it matches. `sides` must not be empty.
pub fn select_variant(sides: &[u32], requested: u32) -> (usize, SizeMatch) {
    if let Some(i) = sides.iter().position(|s| *s == requested) {
        return (i, SizeMatch::Exact);
    }
    let larger = sides
        .iter()
        .enumerate()
        .filter(|(_, s)| **s > requested)
        .min_by_key(|(_, s)| **s);
    if let Some((i, _)) = larger {
        return (i, SizeMatch::Downscale);
    }
    let largest = sides
        .iter()
        .enumerate()
        .max_by_key(|(_, s)| **s)
        .map(|(i, _)| i)
        .unwrap_or(0);
    (largest, SizeMatch::Upscale)
}

fn side_of(img: &RgbaImage) -> u32 {
    img.width.max(img.height)
}

/// Opaque-ish bounds (alpha >= 128) of an image: (min_x, min_y, max_x, max_y), inclusive.
pub fn alpha_bounds(img: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let (mut minx, mut miny, mut maxx, mut maxy) = (u32::MAX, u32::MAX, 0u32, 0u32);
    let mut any = false;
    for y in 0..img.height {
        for x in 0..img.width {
            if img.get_pixel(x, y)[3] >= 128 {
                any = true;
                minx = minx.min(x);
                maxx = maxx.max(x);
                miny = miny.min(y);
                maxy = maxy.max(y);
            }
        }
    }
    any.then_some((minx, miny, maxx, maxy))
}

/// Box-average downscale with hard alpha cleanup.
fn downscale_box_crisp(src: &RgbaImage, dw: u32, dh: u32) -> RgbaImage {
    let mut out = RgbaImage::new_transparent(dw, dh);
    for y in 0..dh {
        let sy0 = (y as f64 * src.height as f64) / dh as f64;
        let sy1 = ((y + 1) as f64 * src.height as f64) / dh as f64;
        for x in 0..dw {
            let sx0 = (x as f64 * src.width as f64) / dw as f64;
            let sx1 = ((x + 1) as f64 * src.width as f64) / dw as f64;
            let iy0 = sy0.floor() as u32;
            let iy1 = ((sy1 - 1e-6).max(sy0).floor() as u32).min(src.height - 1);
            let ix0 = sx0.floor() as u32;
            let ix1 = ((sx1 - 1e-6).max(sx0).floor() as u32).min(src.width - 1);
            let (mut r, mut g, mut b, mut a_sum, mut w_sum, mut cov) = (0f64, 0f64, 0f64, 0f64, 0f64, 0f64);
            for sy in iy0..=iy1 {
                for sx in ix0..=ix1 {
                    let p = src.get_pixel(sx, sy);
                    let a = p[3] as f64 / 255.0;
                    r += p[0] as f64 * a;
                    g += p[1] as f64 * a;
                    b += p[2] as f64 * a;
                    a_sum += p[3] as f64;
                    w_sum += a;
                    cov += 1.0;
                }
            }
            if cov > 0.0 && a_sum / cov >= 110.0 && w_sum > 0.0 {
                out.set_pixel(
                    x,
                    y,
                    [(r / w_sum).round() as u8, (g / w_sum).round() as u8, (b / w_sum).round() as u8, 255],
                );
            }
        }
    }
    out
}

fn resample_nearest(src: &RgbaImage, dw: u32, dh: u32) -> RgbaImage {
    let mut out = RgbaImage::new_transparent(dw, dh);
    for y in 0..dh {
        let sy = ((y as u64 * src.height as u64) / dh as u64).min(src.height as u64 - 1) as u32;
        for x in 0..dw {
            let sx = ((x as u64 * src.width as u64) / dw as u64).min(src.width as u64 - 1) as u32;
            let p = src.get_pixel(sx, sy);
            if p[3] >= 128 {
                out.set_pixel(x, y, [p[0], p[1], p[2], 255]);
            }
        }
    }
    out
}

/// Draws a 1 px dark outline around every opaque pixel (4-neighborhood).
pub fn add_dark_outline(canvas: &RgbaImage) -> RgbaImage {
    let (w, h) = (canvas.width, canvas.height);
    let mut out = canvas.clone();
    let dark = [16u8, 18, 28, 255];
    for y in 0..h {
        for x in 0..w {
            if canvas.get_pixel(x, y)[3] > 0 {
                continue;
            }
            let has = (x > 0 && canvas.get_pixel(x - 1, y)[3] > 0)
                || (x + 1 < w && canvas.get_pixel(x + 1, y)[3] > 0)
                || (y > 0 && canvas.get_pixel(x, y - 1)[3] > 0)
                || (y + 1 < h && canvas.get_pixel(x, y + 1)[3] > 0);
            if has {
                out.set_pixel(x, y, dark);
            }
        }
    }
    out
}

/// Renders each frame at `factor` x its base size. `frames[i]` lists all variants of frame `i`
/// (base image first). The variant is chosen by [`select_variant`] for the target side length;
/// an exact variant is used untouched, others are resampled to the exact target dimensions.
pub fn bake_frames(frames: &[Vec<&RgbaImage>], factor: f64) -> Vec<RgbaImage> {
    frames
        .iter()
        .map(|variants| {
            let base = variants[0];
            let tw = ((base.width as f64 * factor).round() as u32).max(1);
            let th = ((base.height as f64 * factor).round() as u32).max(1);
            let sides: Vec<u32> = variants.iter().map(|v| side_of(v)).collect();
            let (i, m) = select_variant(&sides, tw.max(th));
            let v = variants[i];
            if v.width == tw && v.height == th {
                return v.clone();
            }
            // Variants share the base aspect; resample to the exact target box.
            match m {
                SizeMatch::Upscale => resample_nearest(v, tw, th),
                _ if tw > v.width || th > v.height => resample_nearest(v, tw, th),
                _ => downscale_box_crisp(v, tw, th),
            }
        })
        .collect()
}

/// Caches baked frames per (animation, scale factor) so each combination is computed once.
#[derive(Debug, Default)]
pub struct SizedFrameCache {
    baked: HashMap<(String, u64), Vec<RgbaImage>>,
    builds: usize,
}

impl SizedFrameCache {
    /// Number of bakes performed so far.
    pub fn build_count(&self) -> usize {
        self.builds
    }

    pub fn frames(&mut self, anim_key: &str, frames: &[Vec<&RgbaImage>], factor: f64) -> &[RgbaImage] {
        let key = (anim_key.to_string(), factor.to_bits());
        if !self.baked.contains_key(&key) {
            self.builds += 1;
            self.baked.insert(key.clone(), bake_frames(frames, factor));
        }
        &self.baked[&key]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(side: u32, px: [u8; 4]) -> RgbaImage {
        let mut img = RgbaImage::new_transparent(side, side);
        for y in 0..side {
            for x in 0..side {
                img.set_pixel(x, y, px);
            }
        }
        img
    }

    #[test]
    fn selects_exact_match_first() {
        assert_eq!(select_variant(&[16, 32, 40], 32), (1, SizeMatch::Exact));
    }

    #[test]
    fn selects_smallest_larger_variant_for_downscale() {
        assert_eq!(select_variant(&[40, 64, 16], 24), (0, SizeMatch::Downscale));
        assert_eq!(select_variant(&[64, 48], 32), (1, SizeMatch::Downscale));
    }

    #[test]
    fn selects_largest_when_all_smaller_for_upscale() {
        assert_eq!(select_variant(&[16, 24, 20], 48), (1, SizeMatch::Upscale));
    }

    #[test]
    fn exact_variant_is_used_untouched() {
        let base = solid(40, [255, 0, 0, 255]);
        let v20 = solid(20, [0, 255, 0, 255]);
        let out = bake_frames(&[vec![&base, &v20]], 0.5);
        assert_eq!(out[0], v20);
    }

    #[test]
    fn downscales_from_next_larger_variant() {
        let base = solid(40, [255, 0, 0, 255]);
        let big = solid(64, [0, 0, 255, 255]);
        let out = bake_frames(&[vec![&base, &big]], 0.4);
        assert_eq!((out[0].width, out[0].height), (16, 16));
        // 40 px is the smallest variant larger than 16, so the red base is used.
        assert_eq!(out[0].get_pixel(8, 8), [255, 0, 0, 255]);
    }

    #[test]
    fn upscales_largest_with_nearest_neighbor() {
        let mut small = RgbaImage::new_transparent(4, 4);
        small.set_pixel(1, 1, [10, 200, 30, 255]);
        let out = bake_frames(&[vec![&small]], 2.0);
        assert_eq!((out[0].width, out[0].height), (8, 8));
        assert_eq!(out[0].get_pixel(2, 2), [10, 200, 30, 255]);
        assert_eq!(out[0].get_pixel(3, 3), [10, 200, 30, 255]);
        assert_eq!(out[0].get_pixel(4, 4)[3], 0);
    }

    #[test]
    fn cache_computes_each_animation_size_once() {
        let a = solid(40, [1, 2, 3, 255]);
        let b = solid(40, [4, 5, 6, 255]);
        let frames = vec![vec![&a], vec![&b]];
        let mut cache = SizedFrameCache::default();
        let first = cache.frames("hero", &frames, 0.5).to_vec();
        let second = cache.frames("hero", &frames, 0.5).to_vec();
        assert_eq!(first, second);
        assert_eq!(cache.build_count(), 1);
        cache.frames("hero", &frames, 0.25);
        cache.frames("other", &frames, 0.5);
        assert_eq!(cache.build_count(), 3);
    }
}
