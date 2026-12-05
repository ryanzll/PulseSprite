//! Animation-based tray: tray layers reference pack animations, are bound to a metric and are
//! composited (z-order, shared crop box, per-layer size variants) into the tray icon.

use crate::compositor::{blend_source_over, RgbaImage};
use crate::frame_sizes::{add_dark_outline, alpha_bounds, SizedFrameCache};
use crate::scene::{
    default_opacity, default_scale, default_true, AnimationDef, SceneLayerDef, SceneLayerKind,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A layer of the tray icon. Belongs to the tray only; the desktop sprite has its own layers.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TrayLayerDef {
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Id of the pack animation this layer plays.
    pub animation: String,
    /// Metric that drives the animation (the binding). `None` = unbound, plays at base intensity.
    #[serde(default)]
    pub metric: Option<String>,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default = "default_scale")]
    pub scale: f32,
    #[serde(default)]
    pub z_index: i32,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub visible_gte: Option<f64>,
    #[serde(default)]
    pub visible_lte: Option<f64>,
}

impl TrayLayerDef {
    /// Id of the layer in the scene runtime / per-layer overrides (`tray:<id>`), distinct from
    /// desktop sprite layer ids.
    pub fn runtime_id(&self) -> String {
        format!("tray:{}", self.id)
    }

    /// The layer as a runtime layer (same evaluation as desktop layers).
    pub fn to_layer(&self, anim: &AnimationDef) -> SceneLayerDef {
        let mut layer: SceneLayerDef =
            serde_json::from_str(r#"{"id":"","name":""}"#).expect("minimal layer");
        layer.id = self.runtime_id();
        layer.name = if self.name.is_empty() { anim.name.clone() } else { self.name.clone() };
        layer.kind = SceneLayerKind::Sprite;
        layer.animation = Some(self.animation.clone());
        layer.x = self.x;
        layer.y = self.y;
        layer.scale = self.scale;
        layer.z_index = self.z_index;
        layer.opacity = self.opacity;
        layer.enabled = self.enabled;
        layer.metric = self.metric.clone();
        layer.visible_gte = self.visible_gte;
        layer.visible_lte = self.visible_lte;
        anim.apply_to_layer(&mut layer);
        layer
    }
}

/// One tray layer's images, ready to compose.
pub struct ComposerLayerInput<'a> {
    pub anim_key: &'a str,
    pub x: i32,
    pub y: i32,
    pub scale: f32,
    pub opacity: f32,
    /// Variants of every frame, base image first.
    pub frames: Vec<Vec<&'a RgbaImage>>,
}

struct ComposerLayer {
    frames: Vec<RgbaImage>,
    dx: i32,
    dy: i32,
    opacity: f32,
}

/// Composites the tray layers into a `size` x `size` icon. All layers share one crop box (the
/// union of their opaque areas over all frames, in scene coordinates), so they stay aligned and
/// the sprite never jitters; each layer is baked once with the size variant that fits best.
pub struct TrayComposer {
    size: u32,
    layers: Vec<ComposerLayer>,
    cache: HashMap<Vec<Option<usize>>, RgbaImage>,
}

impl TrayComposer {
    /// `inputs` must be in ascending z-order (drawn first to last).
    pub fn build(inputs: &[ComposerLayerInput<'_>], size: u32, sized: &mut SizedFrameCache) -> Self {
        // Union box of all opaque areas, in layer-space coordinates.
        let (mut bx0, mut by0, mut bx1, mut by1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for l in inputs {
            for variants in &l.frames {
                if let Some((x0, y0, x1, y1)) = alpha_bounds(variants[0]) {
                    let s = l.scale as f64;
                    bx0 = bx0.min(l.x as f64 + x0 as f64 * s);
                    by0 = by0.min(l.y as f64 + y0 as f64 * s);
                    bx1 = bx1.max(l.x as f64 + (x1 + 1) as f64 * s);
                    by1 = by1.max(l.y as f64 + (y1 + 1) as f64 * s);
                }
            }
        }
        if bx1 <= bx0 || by1 <= by0 {
            (bx0, by0, bx1, by1) = (0.0, 0.0, 1.0, 1.0);
        }
        let (bw, bh) = (bx1 - bx0, by1 - by0);
        // 1 px margin around the box for the outline.
        let fit = (size.saturating_sub(2).max(2)) as f64 / bw.max(bh);
        let ox = (size as f64 - bw * fit) / 2.0;
        let oy = (size as f64 - bh * fit) / 2.0;

        let layers = inputs
            .iter()
            .map(|l| {
                let factor = l.scale as f64 * fit;
                let frames = sized.frames(l.anim_key, &l.frames, factor).to_vec();
                ComposerLayer {
                    frames,
                    dx: (ox + (l.x as f64 - bx0) * fit).round() as i32,
                    dy: (oy + (l.y as f64 - by0) * fit).round() as i32,
                    opacity: l.opacity.clamp(0.0, 1.0),
                }
            })
            .collect();
        Self { size, layers, cache: HashMap::new() }
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    /// Number of distinct frame combinations composed so far.
    pub fn cached_count(&self) -> usize {
        self.cache.len()
    }

    /// Composes the layers showing `picks[i]` (frame index, or `None` = layer not drawn).
    pub fn compose(&mut self, picks: &[Option<usize>]) -> &RgbaImage {
        let key: Vec<Option<usize>> = self
            .layers
            .iter()
            .enumerate()
            .map(|(i, l)| picks.get(i).copied().flatten().map(|f| f % l.frames.len().max(1)))
            .collect();
        if !self.cache.contains_key(&key) {
            let img = self.render(&key);
            if self.cache.len() > 256 {
                self.cache.clear();
            }
            self.cache.insert(key.clone(), img);
        }
        &self.cache[&key]
    }

    fn render(&self, picks: &[Option<usize>]) -> RgbaImage {
        let mut canvas = RgbaImage::new_transparent(self.size, self.size);
        for (layer, pick) in self.layers.iter().zip(picks) {
            let Some(f) = pick else { continue };
            let Some(img) = layer.frames.get(*f) else { continue };
            let mut overlay = RgbaImage::new_transparent(self.size, self.size);
            for y in 0..img.height {
                for x in 0..img.width {
                    let (tx, ty) = (x as i32 + layer.dx, y as i32 + layer.dy);
                    if tx < 0 || ty < 0 || tx >= self.size as i32 || ty >= self.size as i32 {
                        continue;
                    }
                    let mut p = img.get_pixel(x, y);
                    if p[3] == 0 {
                        continue;
                    }
                    p[3] = (p[3] as f32 * layer.opacity).round() as u8;
                    overlay.set_pixel(tx as u32, ty as u32, p);
                }
            }
            canvas = blend_source_over(&canvas, &overlay);
        }
        add_dark_outline(&canvas)
    }
}

/// The tray's layers of a loaded pack.
pub struct LoadedTray {
    /// Runtime layers in ascending z-order (same order as the composer layers).
    pub layers: Vec<SceneLayerDef>,
    /// Base image + duration of every frame, per runtime layer id.
    pub frames: HashMap<String, Vec<(RgbaImage, u32)>>,
    pub composer: TrayComposer,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(w: u32, h: u32, px: [u8; 4]) -> RgbaImage {
        let mut img = RgbaImage::new_transparent(w, h);
        for y in 0..h {
            for x in 0..w {
                img.set_pixel(x, y, px);
            }
        }
        img
    }

    fn input<'a>(key: &'a str, x: i32, y: i32, img: &'a RgbaImage) -> ComposerLayerInput<'a> {
        ComposerLayerInput { anim_key: key, x, y, scale: 1.0, opacity: 1.0, frames: vec![vec![img]] }
    }

    #[test]
    fn layers_are_composed_in_z_order_and_later_layers_cover_earlier_ones() {
        let red = block(8, 8, [255, 0, 0, 255]);
        let blue = block(4, 4, [0, 0, 255, 255]);
        // Same position: the second (higher z) layer is drawn on top.
        let mut c = TrayComposer::build(
            &[input("a", 0, 0, &red), input("b", 2, 2, &blue)],
            24,
            &mut SizedFrameCache::default(),
        );
        let img = c.compose(&[Some(0), Some(0)]).clone();
        let red_only = c.compose(&[Some(0), None]).clone();
        let blue_only = c.compose(&[None, Some(0)]).clone();
        assert_eq!(img.get_pixel(12, 12), [0, 0, 255, 255], "blue on top in the middle");
        assert_eq!(img.get_pixel(4, 4), [255, 0, 0, 255], "red visible at the border of the box");
        assert_eq!(red_only.get_pixel(12, 12), [255, 0, 0, 255]);
        assert_eq!(blue_only.get_pixel(4, 4)[3], 0);
        // Reversed order flips which one covers the other.
        let mut r = TrayComposer::build(
            &[input("b", 2, 2, &blue), input("a", 0, 0, &red)],
            24,
            &mut SizedFrameCache::default(),
        );
        assert_eq!(r.compose(&[Some(0), Some(0)]).get_pixel(12, 12), [255, 0, 0, 255]);
    }

    #[test]
    fn shared_crop_box_keeps_layers_aligned_and_fills_the_icon() {
        // A 16x16 body with a 4x4 mark in its lower-right corner, far from the origin.
        let body = block(16, 16, [10, 200, 10, 255]);
        let mark = block(4, 4, [250, 250, 0, 255]);
        let mut c = TrayComposer::build(
            &[input("b", 10, 20, &body), input("m", 22, 32, &mark)],
            16,
            &mut SizedFrameCache::default(),
        );
        let img = c.compose(&[Some(0), Some(0)]).clone();
        // Union box is the body (16x16), fitted into 14x14 with a 1 px margin: scale 14/16.
        // The mark sits at box offset (12,12) -> pixel 1 + 12*14/16 = 11.5 -> 12 .. 15.
        assert_eq!(img.get_pixel(1, 1), [10, 200, 10, 255], "body fills the box from the margin");
        assert_eq!(img.get_pixel(10, 10), [10, 200, 10, 255]);
        assert_eq!(img.get_pixel(13, 13), [250, 250, 0, 255], "mark stays on the same body corner");
        assert_eq!(img.get_pixel(0, 5), [16, 18, 28, 255], "dark outline around the union");
    }

    #[test]
    fn size_variants_are_selected_per_layer_and_hidden_layers_are_skipped() {
        let base = block(32, 32, [1, 1, 1, 255]);
        let exact = block(16, 16, [200, 0, 200, 255]);
        let mut c = TrayComposer::build(
            &[ComposerLayerInput {
                anim_key: "v",
                x: 0,
                y: 0,
                scale: 1.0,
                opacity: 1.0,
                frames: vec![vec![&base, &exact]],
            }],
            18,
            &mut SizedFrameCache::default(),
        );
        // Box 32x32 fitted to 16 px: the exact 16 px variant is used untouched.
        assert_eq!(c.compose(&[Some(0)]).get_pixel(9, 9), [200, 0, 200, 255]);
        assert_eq!(c.compose(&[None]).get_pixel(9, 9)[3], 0);
        let n = c.cached_count();
        c.compose(&[Some(0)]);
        assert_eq!(c.cached_count(), n, "compositions are cached");
    }
}
