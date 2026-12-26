pub mod outline;
pub mod palette;
pub mod shading;
pub mod shadow;

use pixelsprite_core::{AnimationKind, DirectionSpec, RenderPreset};
use pixelsprite_render::RenderedFrame;

pub use outline::shade_and_outline;
pub use palette::{quantize_global_palette, QuantizedSpriteSet};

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
    let pixel_frames: Vec<PixelFrame> = rendered
        .iter()
        .map(|frame| {
            let mut rgba = shade_and_outline(&frame.gbuffer, preset);
            if preset.ground_shadow {
                shadow::apply_ground_shadow(&mut rgba, &frame.gbuffer);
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

    quantize_global_palette(pixel_frames, preset.max_opaque_colors)
}
