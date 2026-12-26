use image::ImageFormat;
use pixelsprite_core::RenderPreset;
use pixelsprite_pixel::QuantizedSpriteSet;
use pixelsprite_render::GlobalFraming;
use serde::{Deserialize, Serialize};

use crate::atlas::EncodedAtlasPage;
use crate::ExportError;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValidationReport {
    pub ok: bool,
    pub frame_count: usize,
    pub expected_frame_count: usize,
    pub palette_colors: usize,
    pub png_webp_parity: bool,
    pub empty_frames: usize,
    pub clipped_frames: usize,
    pub framing_warning: Option<String>,
    pub idle_height_ratio: f32,
    pub png_bytes: u64,
    pub webp_bytes: u64,
    pub duration_ms: u64,
    pub errors: Vec<String>,
}

pub fn normalize_transparent_rgb(rgba: &mut [[u8; 4]]) {
    for px in rgba {
        if px[3] == 0 {
            *px = [0, 0, 0, 0];
        }
    }
}

fn normalize_transparent_bytes(bytes: &mut [u8]) {
    let (chunks, _) = bytes.as_chunks_mut::<4>();
    normalize_transparent_rgb(chunks);
}

pub fn verify_png_webp_parity(png_bytes: &[u8], webp_bytes: &[u8]) -> Result<bool, ExportError> {
    let mut png_img =
        image::load_from_memory_with_format(png_bytes, ImageFormat::Png)?.into_rgba8();
    let mut webp_img =
        image::load_from_memory_with_format(webp_bytes, ImageFormat::WebP)?.into_rgba8();

    if png_img.dimensions() != webp_img.dimensions() {
        return Ok(false);
    }

    normalize_transparent_bytes(png_img.as_mut());
    normalize_transparent_bytes(webp_img.as_mut());

    Ok(png_img.as_raw() == webp_img.as_raw())
}

pub(crate) fn validate_bundle(
    preset: &RenderPreset,
    framing: &GlobalFraming,
    sprites: &QuantizedSpriteSet,
    pages: &[EncodedAtlasPage],
    duration_ms: u64,
) -> Result<ValidationReport, ExportError> {
    let expected_frame_count = preset
        .animations
        .iter()
        .map(|a| a.frame_count as usize)
        .sum::<usize>()
        .saturating_mul(preset.directions.len());
    let frame_count = sprites.frames.len();
    let palette_colors = sprites.palette.len();
    let max_palette_colors = preset.max_opaque_colors.saturating_add(1);

    let mut empty_frames = 0usize;
    let mut clipped_frames = 0usize;

    let check_top = preset.margin_top_px >= 2;
    let check_bottom = preset.margin_bottom_px >= 2;
    let check_side = preset.margin_side_px >= 2;

    for frame in &sprites.frames {
        let w = frame.width as usize;
        let h = frame.height as usize;
        let mut opaque = 0usize;
        let mut clipped = false;

        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                if frame.rgba.get(idx).is_some_and(|p| p[3] > 0) {
                    opaque += 1;
                    if (check_top && y == 0)
                        || (check_bottom && y + 1 == h)
                        || (check_side && (x == 0 || x + 1 == w))
                    {
                        clipped = true;
                    }
                }
            }
        }

        if opaque == 0 {
            empty_frames += 1;
        }
        if clipped {
            clipped_frames += 1;
        }
    }

    let mut png_webp_parity = !pages.is_empty();
    let mut png_bytes = 0u64;
    let mut webp_bytes = 0u64;

    for page in pages {
        png_bytes = png_bytes.saturating_add(page.png_bytes.len() as u64);
        webp_bytes = webp_bytes.saturating_add(page.webp_bytes.len() as u64);
        if !verify_png_webp_parity(&page.png_bytes, &page.webp_bytes)? {
            png_webp_parity = false;
        }
    }

    let mut errors = Vec::new();
    if frame_count != expected_frame_count {
        errors.push(format!(
            "frame_count {frame_count} does not match expected {expected_frame_count}"
        ));
    }
    if palette_colors > max_palette_colors {
        errors.push(format!(
            "palette_colors {palette_colors} exceeds max {max_palette_colors}"
        ));
    }
    if empty_frames > 0 {
        errors.push(format!("{empty_frames} empty frame(s) detected"));
    }
    if clipped_frames > 0 {
        errors.push(format!("{clipped_frames} clipped frame(s) detected"));
    }
    if !png_webp_parity {
        errors.push("PNG and lossless WebP decoded RGBA bytes do not match".to_string());
    }

    let ok = errors.is_empty();

    Ok(ValidationReport {
        ok,
        frame_count,
        expected_frame_count,
        palette_colors,
        png_webp_parity,
        empty_frames,
        clipped_frames,
        framing_warning: framing.framing_warning.clone(),
        idle_height_ratio: framing.idle_height_ratio,
        png_bytes,
        webp_bytes,
        duration_ms,
        errors,
    })
}
