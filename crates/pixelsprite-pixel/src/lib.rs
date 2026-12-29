pub mod outline;
pub mod palette;
pub mod shading;
pub mod shadow;

use std::collections::BTreeSet;

use pixelsprite_core::{AnimationKind, DirectionSpec, RenderPreset};
use pixelsprite_render::RenderedFrame;

pub use outline::shade_and_outline;
pub use palette::{
    quantize_global_palette, quantize_global_palette_with_protected, QuantizedSpriteSet,
};
pub use shadow::SHADOW_RGBA;

#[derive(Debug, Clone, PartialEq)]
pub struct PixelFrame {
    pub animation: AnimationKind,
    pub direction: DirectionSpec,
    pub frame_index: u32,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<[u8; 4]>,
}

pub fn process_frames(rendered: &[RenderedFrame], preset: &RenderPreset) -> QuantizedSpriteSet {
    let mut protected = BTreeSet::new();
    let pixel_frames: Vec<PixelFrame> = rendered
        .iter()
        .map(|frame| {
            let mut rgba = shade_and_outline(&frame.gbuffer, preset);
            for (idx, &is_emissive) in frame.gbuffer.emissive.iter().enumerate() {
                if is_emissive && rgba.get(idx).is_some_and(|p| p[3] > 0) {
                    let px = rgba[idx];
                    protected.insert([px[0], px[1], px[2]]);
                }
            }
            if preset.ground_shadow {
                shadow::apply_ground_shadow(
                    &mut rgba,
                    frame.gbuffer.width,
                    frame.gbuffer.height,
                    &frame.ground_shadow,
                );
            }
            PixelFrame {
                animation: frame.animation,
                direction: frame.direction.clone(),
                frame_index: frame.frame_index,
                width: frame.gbuffer.width,
                height: frame.gbuffer.height,
                rgba,
            }
        })
        .collect();

    if preset.ground_shadow {
        protected.insert(shadow::SHADOW_RGB);
    }
    let protected_vec: Vec<[u8; 3]> = protected.into_iter().collect();
    quantize_global_palette_with_protected(&protected_vec, pixel_frames, preset.max_opaque_colors)
}
