use std::collections::BTreeMap;

use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::{ExtendedColorType, ImageEncoder};
use pixelsprite_core::{AnimationKind, RenderPreset};
use pixelsprite_pixel::QuantizedSpriteSet;
use pixelsprite_render::GlobalFraming;
use serde::{Deserialize, Serialize};

use crate::ExportError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RectMeta {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PivotMeta {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtlasPageMeta {
    pub page: u32,
    pub w: u32,
    pub h: u32,
    pub png: String,
    pub webp: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameMeta {
    pub animation: AnimationKind,
    pub direction: String,
    pub frame_index: u32,
    pub page: u32,
    pub rect: RectMeta,
    pub pivot: PivotMeta,
}

pub(crate) struct EncodedAtlasPage {
    pub meta: AtlasPageMeta,
    pub png_bytes: Vec<u8>,
    pub webp_bytes: Vec<u8>,
}

pub(crate) struct PackedAtlas {
    pub pages: Vec<EncodedAtlasPage>,
    pub frames: Vec<FrameMeta>,
}

pub(crate) fn encode_png_rgba(
    rgba: &[u8],
    width: u32,
    height: u32,
) -> Result<Vec<u8>, ExportError> {
    let mut buf = Vec::new();
    PngEncoder::new(&mut buf).write_image(rgba, width, height, ExtendedColorType::Rgba8)?;
    Ok(buf)
}

pub(crate) fn encode_webp_lossless_rgba(
    rgba: &[u8],
    width: u32,
    height: u32,
) -> Result<Vec<u8>, ExportError> {
    let mut buf = Vec::new();
    WebPEncoder::new_lossless(&mut buf).write_image(
        rgba,
        width,
        height,
        ExtendedColorType::Rgba8,
    )?;
    Ok(buf)
}

pub(crate) fn encode_indexed_png_rgba(
    rgba: &[u8],
    width: u32,
    height: u32,
    palette: &[[u8; 4]],
) -> Result<Vec<u8>, ExportError> {
    if palette.is_empty() || palette.len() > 256 {
        return encode_png_rgba(rgba, width, height);
    }

    let mut lut: BTreeMap<[u8; 4], u8> = BTreeMap::new();
    let mut plte = Vec::with_capacity(palette.len() * 3);
    let mut trns = Vec::with_capacity(palette.len());
    for (idx, &entry) in palette.iter().enumerate() {
        let normalized = if entry[3] == 0 {
            [0, 0, 0, 0]
        } else {
            [entry[0], entry[1], entry[2], 255]
        };
        lut.entry(normalized).or_insert(idx as u8);
        plte.push(normalized[0]);
        plte.push(normalized[1]);
        plte.push(normalized[2]);
        trns.push(normalized[3]);
    }

    let pixel_count = (width as usize).saturating_mul(height as usize);
    let mut indices = Vec::with_capacity(pixel_count);
    for &chunk in rgba.as_chunks::<4>().0 {
        let key = if chunk[3] == 0 {
            [0, 0, 0, 0]
        } else {
            [chunk[0], chunk[1], chunk[2], 255]
        };
        let Some(&idx) = lut.get(&key) else {
            return encode_png_rgba(rgba, width, height);
        };
        indices.push(idx);
    }

    let mut buf = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut buf, width, height);
        encoder.set_color(png::ColorType::Indexed);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::High);
        encoder.set_palette(plte);
        encoder.set_trns(trns);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&indices)?;
    }
    Ok(buf)
}

pub(crate) fn encode_palette_png(palette: &[[u8; 4]]) -> Result<Vec<u8>, ExportError> {
    let swatch = 8u32;
    let count = (palette.len() as u32).max(1);
    let width = count * swatch;
    let height = swatch;
    let mut buf = vec![0u8; (width * height * 4) as usize];

    for (idx, &color) in palette.iter().enumerate() {
        let px = if color[3] == 0 {
            [0, 0, 0, 0]
        } else {
            [color[0], color[1], color[2], 255]
        };
        let x0 = (idx as u32) * swatch;
        for y in 0..height {
            for dx in 0..swatch {
                let dst = ((y * width + (x0 + dx)) * 4) as usize;
                buf[dst..dst + 4].copy_from_slice(&px);
            }
        }
    }

    encode_indexed_png_rgba(&buf, width, height, palette)
}

pub(crate) fn pack_atlas_pages(
    preset: &RenderPreset,
    framing: &GlobalFraming,
    sprites: &QuantizedSpriteSet,
) -> Result<PackedAtlas, ExportError> {
    let sprite_size = preset.sprite_size;
    if sprite_size == 0 {
        return Err(ExportError::InvalidSpriteDimensions(
            "sprite_size must be > 0".to_string(),
        ));
    }

    let expected_pixels = (sprite_size as usize).saturating_mul(sprite_size as usize);
    for (idx, frame) in sprites.frames.iter().enumerate() {
        if frame.width != sprite_size
            || frame.height != sprite_size
            || frame.rgba.len() != expected_pixels
        {
            return Err(ExportError::InvalidSpriteDimensions(format!(
                "frame {idx} dimensions {}x{} ({} px) do not match sprite_size {sprite_size}",
                frame.width,
                frame.height,
                frame.rgba.len()
            )));
        }
    }

    let cols = (preset.max_atlas_dim / sprite_size).max(1);
    let rows = (preset.max_atlas_dim / sprite_size).max(1);
    let cells_per_page = (cols as usize).saturating_mul(rows as usize).max(1);
    let total_frames = sprites.frames.len();
    let total_pages = if total_frames == 0 {
        1
    } else {
        total_frames.div_ceil(cells_per_page)
    };

    let pivot = PivotMeta {
        x: framing.pivot_px[0],
        y: framing.pivot_px[1],
    };

    let mut pages = Vec::with_capacity(total_pages);
    let mut frames_meta = Vec::with_capacity(total_frames);

    for page_idx in 0..total_pages {
        let start = page_idx * cells_per_page;
        let end = (start + cells_per_page).min(total_frames);
        let slice = &sprites.frames[start..end];
        let count = slice.len() as u32;

        let page_cols = if count == 0 { 1 } else { count.min(cols) };
        let page_rows = if count == 0 { 1 } else { count.div_ceil(cols) };
        let page_w = page_cols * sprite_size;
        let page_h = page_rows * sprite_size;

        let mut page_rgba = vec![0u8; (page_w as usize) * (page_h as usize) * 4];

        for (local_idx, frame) in slice.iter().enumerate() {
            let cell_col = (local_idx as u32) % cols;
            let cell_row = (local_idx as u32) / cols;
            let cell_x = cell_col * sprite_size;
            let cell_y = cell_row * sprite_size;

            for sy in 0..sprite_size {
                let src_row = (sy as usize) * (sprite_size as usize);
                let dst_y = (cell_y + sy) as usize;
                for sx in 0..sprite_size {
                    let mut px = frame.rgba[src_row + (sx as usize)];
                    if px[3] == 0 {
                        px = [0, 0, 0, 0];
                    }
                    let dst = (dst_y * (page_w as usize) + ((cell_x + sx) as usize)) * 4;
                    page_rgba[dst..dst + 4].copy_from_slice(&px);
                }
            }

            frames_meta.push(FrameMeta {
                animation: frame.animation,
                direction: frame.direction.name.clone(),
                frame_index: frame.frame_index,
                page: page_idx as u32,
                rect: RectMeta {
                    x: cell_x,
                    y: cell_y,
                    w: sprite_size,
                    h: sprite_size,
                },
                pivot,
            });
        }

        let (png_name, webp_name) = if total_pages == 1 {
            ("atlas.png".to_string(), "atlas.webp".to_string())
        } else {
            (
                format!("atlas_{page_idx}.png"),
                format!("atlas_{page_idx}.webp"),
            )
        };

        let png_bytes = encode_indexed_png_rgba(&page_rgba, page_w, page_h, &sprites.palette)?;
        let webp_bytes = encode_webp_lossless_rgba(&page_rgba, page_w, page_h)?;

        pages.push(EncodedAtlasPage {
            meta: AtlasPageMeta {
                page: page_idx as u32,
                w: page_w,
                h: page_h,
                png: png_name,
                webp: webp_name,
            },
            png_bytes,
            webp_bytes,
        });
    }

    Ok(PackedAtlas {
        pages,
        frames: frames_meta,
    })
}
