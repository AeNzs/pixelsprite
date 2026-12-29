pub mod atlas;
pub mod preview;
pub mod validate;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use pixelsprite_core::{
    blake3_hex, spec_hash, AnimationKind, CoreError, DirectionSpec, MonsterSpec, RenderPreset,
    GENERATOR_VERSION, PIPELINE_REV, SCHEMA_VERSION,
};
use pixelsprite_pixel::QuantizedSpriteSet;
use pixelsprite_render::GlobalFraming;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use atlas::{AtlasPageMeta, FrameMeta, PivotMeta, RectMeta};
pub use validate::{normalize_transparent_rgb, verify_png_webp_parity, ValidationReport};

static ATOMIC_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("core error: {0}")]
    Core(#[from] CoreError),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("json serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("image error: {0}")]
    Image(#[from] image::ImageError),

    #[error("png encoding error: {0}")]
    PngEncode(#[from] png::EncodingError),

    #[error("invalid output directory: {0}")]
    InvalidOutputDir(String),

    #[error("invalid sprite dimensions: {0}")]
    InvalidSpriteDimensions(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportResult {
    pub output_dir: PathBuf,
    pub metadata_path: PathBuf,
    pub validation: ValidationReport,
}

#[derive(Serialize)]
struct ConfigBundle<'a> {
    spec: &'a MonsterSpec,
    preset: &'a RenderPreset,
}

#[derive(Serialize)]
struct SpriteSizeMeta {
    w: u32,
    h: u32,
}

#[derive(Serialize)]
struct PaletteMeta {
    max_colors: usize,
    actual_colors: usize,
    transparent_index: usize,
    file: &'static str,
}

#[derive(Serialize)]
struct CameraMeta {
    projection: &'static str,
    elevation_deg: f32,
}

#[derive(Serialize)]
struct AnimationMeta {
    name: &'static str,
    #[serde(rename = "loop")]
    loop_anim: bool,
    frame_durations_ms: Vec<u32>,
    frame_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayloadFileMeta {
    pub file: String,
    pub bytes: u64,
    pub blake3: String,
}

#[derive(Serialize)]
struct PreviewValidation<'a> {
    ok: bool,
    frame_count: usize,
    expected_frame_count: usize,
    palette_colors: usize,
    png_webp_parity: bool,
    empty_frames: usize,
    clipped_frames: usize,
    disconnected_frames: usize,
    framing_warning: &'a Option<String>,
    connectivity_warning: &'a Option<String>,
    idle_height_ratio: f32,
    png_bytes: u64,
    webp_bytes: u64,
    errors: &'a [String],
}

#[derive(Serialize)]
struct MetadataDoc<'a> {
    schema_version: u32,
    generator_version: &'static str,
    pipeline_rev: u32,
    asset_id: &'a str,
    seed: u64,
    spec_hash: String,
    effective_hash: &'a str,
    sprite_size: SpriteSizeMeta,
    atlas_pages: Vec<AtlasPageMeta>,
    palette: PaletteMeta,
    camera: CameraMeta,
    directions: &'a [DirectionSpec],
    animations: Vec<AnimationMeta>,
    frames: Vec<FrameMeta>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    payload_files: Vec<PayloadFileMeta>,
}

fn animation_kind_name(kind: AnimationKind) -> &'static str {
    match kind {
        AnimationKind::Idle => "idle",
        AnimationKind::Walk => "walk",
        AnimationKind::Attack => "attack",
        AnimationKind::Hit => "hit",
        AnimationKind::Death => "death",
        AnimationKind::Special => "special",
        AnimationKind::Jump => "jump",
        AnimationKind::Fall => "fall",
        AnimationKind::DodgeRoll => "dodge_roll",
        AnimationKind::GroundSlam => "ground_slam",
        AnimationKind::LedgeGrab => "ledge_grab",
    }
}

pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(char::from(TABLE[((n >> 18) & 0x3f) as usize]));
        out.push(char::from(TABLE[((n >> 12) & 0x3f) as usize]));
        if chunk.len() > 1 {
            out.push(char::from(TABLE[((n >> 6) & 0x3f) as usize]));
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(char::from(TABLE[(n & 0x3f) as usize]));
        } else {
            out.push('=');
        }
    }
    out
}

fn resolve_output_dir(output_dir: &Path) -> Result<PathBuf, ExportError> {
    let resolved = match output_dir.parent() {
        None => std::env::current_dir()?.join(output_dir),
        Some(p) if p.as_os_str().is_empty() => std::env::current_dir()?.join(output_dir),
        Some(_) => output_dir.to_path_buf(),
    };
    if resolved.file_name().is_none() {
        return Err(ExportError::InvalidOutputDir(format!(
            "output directory '{}' has no final path component",
            output_dir.display()
        )));
    }
    Ok(resolved)
}

fn atomic_swap_dir(tmp_dir: &Path, target_dir: &Path, bak_dir: &Path) -> Result<(), ExportError> {
    if target_dir.exists() {
        fs::rename(target_dir, bak_dir)?;
        if let Err(err) = fs::rename(tmp_dir, target_dir) {
            let _ = fs::rename(bak_dir, target_dir);
            let _ = fs::remove_dir_all(tmp_dir);
            return Err(err.into());
        }
        let _ = fs::remove_dir_all(bak_dir);
    } else if let Err(err) = fs::rename(tmp_dir, target_dir) {
        let _ = fs::remove_dir_all(tmp_dir);
        return Err(err.into());
    }
    Ok(())
}

pub fn pack_and_export(
    spec: &MonsterSpec,
    preset: &RenderPreset,
    framing: &GlobalFraming,
    sprites: &QuantizedSpriteSet,
    effective_hash: &str,
    duration_ms: u64,
    output_dir: &Path,
) -> Result<ExportResult, ExportError> {
    let resolved_dir = resolve_output_dir(output_dir)?;
    let parent = resolved_dir.parent().ok_or_else(|| {
        ExportError::InvalidOutputDir(format!(
            "output directory '{}' has no parent",
            resolved_dir.display()
        ))
    })?;
    let name = resolved_dir
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| {
            ExportError::InvalidOutputDir(format!(
                "output directory '{}' is not valid UTF-8",
                resolved_dir.display()
            ))
        })?;

    let packed = atlas::pack_atlas_pages(preset, framing, sprites)?;
    let validation =
        validate::validate_bundle(preset, framing, sprites, &packed.pages, duration_ms)?;
    if !validation.ok {
        // Invariant: gate on validation.ok before creating or swapping any output files
        // so a failing render never overwrites a previously valid bundle.
        return Ok(ExportResult {
            metadata_path: resolved_dir.join("metadata.json"),
            output_dir: resolved_dir,
            validation,
        });
    }

    fs::create_dir_all(parent)?;

    let palette_png = atlas::encode_palette_png(&sprites.palette)?;

    let config_json = serde_json::to_string_pretty(&ConfigBundle { spec, preset })?;
    let validation_json = serde_json::to_string_pretty(&validation)?;
    let preview_validation_json = serde_json::to_string_pretty(&PreviewValidation {
        ok: validation.ok,
        frame_count: validation.frame_count,
        expected_frame_count: validation.expected_frame_count,
        palette_colors: validation.palette_colors,
        png_webp_parity: validation.png_webp_parity,
        empty_frames: validation.empty_frames,
        clipped_frames: validation.clipped_frames,
        disconnected_frames: validation.disconnected_frames,
        framing_warning: &validation.framing_warning,
        connectivity_warning: &validation.connectivity_warning,
        idle_height_ratio: validation.idle_height_ratio,
        png_bytes: validation.png_bytes,
        webp_bytes: validation.webp_bytes,
        errors: &validation.errors,
    })?;

    let animations_meta: Vec<AnimationMeta> = preset
        .animations
        .iter()
        .map(|a| AnimationMeta {
            name: animation_kind_name(a.kind),
            loop_anim: a.loop_anim,
            frame_durations_ms: vec![a.frame_duration_ms; a.frame_count as usize],
            frame_count: a.frame_count,
        })
        .collect();

    let mut metadata_doc = MetadataDoc {
        schema_version: SCHEMA_VERSION,
        generator_version: GENERATOR_VERSION,
        pipeline_rev: PIPELINE_REV,
        asset_id: &spec.id,
        seed: spec.seed,
        spec_hash: spec_hash(spec)?,
        effective_hash,
        sprite_size: SpriteSizeMeta {
            w: preset.sprite_size,
            h: preset.sprite_size,
        },
        atlas_pages: packed.pages.iter().map(|p| p.meta.clone()).collect(),
        palette: PaletteMeta {
            max_colors: preset.max_opaque_colors.saturating_add(1),
            actual_colors: sprites.palette.len(),
            transparent_index: sprites.transparent_index,
            file: "palette.png",
        },
        camera: CameraMeta {
            projection: "orthographic",
            elevation_deg: preset.camera_elevation_deg,
        },
        directions: &preset.directions,
        animations: animations_meta,
        frames: packed.frames,
        payload_files: Vec::new(),
    };

    // Build preview.html from timing-free validation and payload-manifest-free metadata
    // so preview.html is deterministic and can be checksummed in metadata.json without self-hashing.
    let preview_metadata_json = serde_json::to_string_pretty(&metadata_doc)?;
    // Embed whichever lossless encoding is smaller (Indexed PNG is typically ~2.5x smaller than WebP here).
    let mut atlas_data_uris = BTreeMap::new();
    for page in &packed.pages {
        let uri = if page.png_bytes.len() <= page.webp_bytes.len() {
            format!("data:image/png;base64,{}", encode_base64(&page.png_bytes))
        } else {
            format!("data:image/webp;base64,{}", encode_base64(&page.webp_bytes))
        };
        atlas_data_uris.insert(page.meta.page, uri);
    }
    let palette_data_uri = format!("data:image/png;base64,{}", encode_base64(&palette_png));
    let preview_html = preview::render_preview_html(
        &preview_metadata_json,
        &preview_validation_json,
        &atlas_data_uris,
        &palette_data_uri,
    );

    let mut payload_files = Vec::with_capacity(3 + packed.pages.len() * 2);
    payload_files.push(PayloadFileMeta {
        file: "config.json".to_string(),
        bytes: config_json.len() as u64,
        blake3: blake3_hex(config_json.as_bytes()),
    });
    payload_files.push(PayloadFileMeta {
        file: "palette.png".to_string(),
        bytes: palette_png.len() as u64,
        blake3: blake3_hex(&palette_png),
    });
    payload_files.push(PayloadFileMeta {
        file: "preview.html".to_string(),
        bytes: preview_html.len() as u64,
        blake3: blake3_hex(preview_html.as_bytes()),
    });
    for page in &packed.pages {
        payload_files.push(PayloadFileMeta {
            file: page.meta.png.clone(),
            bytes: page.png_bytes.len() as u64,
            blake3: blake3_hex(&page.png_bytes),
        });
        payload_files.push(PayloadFileMeta {
            file: page.meta.webp.clone(),
            bytes: page.webp_bytes.len() as u64,
            blake3: blake3_hex(&page.webp_bytes),
        });
    }
    metadata_doc.payload_files = payload_files;
    let metadata_json = serde_json::to_string_pretty(&metadata_doc)?;

    let seq = ATOMIC_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let tmp_dir = parent.join(format!(".tmp_{name}_{pid}_{seq}"));
    let bak_dir = parent.join(format!(".bak_{name}_{pid}_{seq}"));

    if tmp_dir.exists() {
        fs::remove_dir_all(&tmp_dir)?;
    }
    fs::create_dir_all(&tmp_dir)?;

    let write_res: Result<(), ExportError> = (|| {
        fs::write(tmp_dir.join("config.json"), config_json.as_bytes())?;
        fs::write(tmp_dir.join("metadata.json"), metadata_json.as_bytes())?;
        fs::write(tmp_dir.join("validation.json"), validation_json.as_bytes())?;
        fs::write(tmp_dir.join("palette.png"), &palette_png)?;
        fs::write(tmp_dir.join("preview.html"), preview_html.as_bytes())?;
        for page in &packed.pages {
            fs::write(tmp_dir.join(&page.meta.png), &page.png_bytes)?;
            fs::write(tmp_dir.join(&page.meta.webp), &page.webp_bytes)?;
        }
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(err);
    }

    atomic_swap_dir(&tmp_dir, &resolved_dir, &bak_dir)?;

    Ok(ExportResult {
        metadata_path: resolved_dir.join("metadata.json"),
        output_dir: resolved_dir,
        validation,
    })
}

#[cfg(test)]
mod tests {
    use super::resolve_output_dir;
    use std::path::Path;

    #[test]
    fn resolves_single_segment_relative_path_against_current_dir() {
        let resolved = resolve_output_dir(Path::new("out_bundle")).expect("resolve");
        assert!(resolved.is_absolute());
        assert_eq!(
            resolved.file_name().and_then(|n| n.to_str()),
            Some("out_bundle")
        );
        assert!(resolved.parent().is_some());
    }
}
