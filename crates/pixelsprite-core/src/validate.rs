use std::collections::BTreeSet;

use crate::preset::RenderPreset;
use crate::spec::{CoreError, MonsterSpec, SCHEMA_VERSION};

const WINDOWS_RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

pub fn parse_hex_color(hex: &str) -> Result<[u8; 3], CoreError> {
    let bytes = hex.as_bytes();
    if bytes.len() != 7 || bytes[0] != b'#' || !bytes[1..].iter().all(u8::is_ascii_hexdigit) {
        return Err(CoreError::InvalidHexColor(hex.to_string()));
    }
    let r = u8::from_str_radix(&hex[1..3], 16)
        .map_err(|_| CoreError::InvalidHexColor(hex.to_string()))?;
    let g = u8::from_str_radix(&hex[3..5], 16)
        .map_err(|_| CoreError::InvalidHexColor(hex.to_string()))?;
    let b = u8::from_str_radix(&hex[5..7], 16)
        .map_err(|_| CoreError::InvalidHexColor(hex.to_string()))?;
    Ok([r, g, b])
}

pub(crate) fn is_valid_asset_id(id: &str) -> bool {
    if id.is_empty() || id.len() > 64 {
        return false;
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return false;
    }
    let upper = id.to_ascii_uppercase();
    !WINDOWS_RESERVED_NAMES.contains(&upper.as_str())
}

fn check_vec3_bounds(v: [f32; 3], min: f32, max: f32, label: &str) -> Result<(), CoreError> {
    for (idx, &val) in v.iter().enumerate() {
        if !val.is_finite() || val < min || val > max {
            return Err(CoreError::InvalidTransform(format!(
                "{label}[{idx}]={val} must be finite and in {min}..={max}"
            )));
        }
    }
    Ok(())
}

pub fn validate_spec(spec: &MonsterSpec) -> Result<(), CoreError> {
    if spec.schema_version != SCHEMA_VERSION {
        return Err(CoreError::UnsupportedSchemaVersion(spec.schema_version));
    }
    if !is_valid_asset_id(&spec.id) {
        return Err(CoreError::InvalidAssetId(spec.id.clone()));
    }
    if spec.palette_groups.is_empty() {
        return Err(CoreError::EmptyPalette);
    }
    for hex in spec.palette_groups.values() {
        let _ = parse_hex_color(hex)?;
    }
    if spec.parts.is_empty() {
        return Err(CoreError::EmptyParts);
    }

    let mut seen_part_ids = BTreeSet::new();
    for part in &spec.parts {
        if part.id.is_empty() {
            return Err(CoreError::InvalidTransform(
                "part.id must not be empty".to_string(),
            ));
        }
        if !seen_part_ids.insert(part.id.as_str()) {
            return Err(CoreError::DuplicatePartId(part.id.clone()));
        }
        if !spec.palette_groups.contains_key(&part.mat) {
            return Err(CoreError::UnknownMaterial(part.mat.clone()));
        }
        check_vec3_bounds(part.pos, -5.0, 5.0, "pos")?;
        check_vec3_bounds(part.rot, -360.0, 360.0, "rot")?;
        check_vec3_bounds(part.size, 0.01, 5.0, "size")?;
        if let Some(pivot) = part.pivot_override {
            check_vec3_bounds(pivot, -5.0, 5.0, "pivot_override")?;
        }
    }
    Ok(())
}

pub fn validate_preset(preset: &RenderPreset) -> Result<(), CoreError> {
    if !matches!(preset.sprite_size, 32 | 64 | 128) {
        return Err(CoreError::InvalidPreset(format!(
            "sprite_size {} must be one of 32, 64, 128",
            preset.sprite_size
        )));
    }
    if !preset.camera_elevation_deg.is_finite()
        || preset.camera_elevation_deg < -89.0
        || preset.camera_elevation_deg > 89.0
    {
        return Err(CoreError::InvalidPreset(format!(
            "camera_elevation_deg {} must be finite in -89.0..=89.0",
            preset.camera_elevation_deg
        )));
    }
    if preset.directions.is_empty() {
        return Err(CoreError::InvalidPreset(
            "directions must not be empty".to_string(),
        ));
    }
    for dir in &preset.directions {
        if dir.name.is_empty() {
            return Err(CoreError::InvalidPreset(
                "direction name must not be empty".to_string(),
            ));
        }
        if !dir.yaw_deg.is_finite() {
            return Err(CoreError::InvalidPreset(format!(
                "direction '{}' yaw_deg must be finite",
                dir.name
            )));
        }
    }
    if preset.animations.is_empty() {
        return Err(CoreError::InvalidPreset(
            "animations must not be empty".to_string(),
        ));
    }
    for anim in &preset.animations {
        if anim.frame_count < 1 || anim.frame_duration_ms < 1 {
            return Err(CoreError::InvalidPreset(format!(
                "animation {:?} frame_count and frame_duration_ms must be >= 1",
                anim.kind
            )));
        }
    }
    if preset.max_opaque_colors < 1 || preset.max_opaque_colors > 63 {
        return Err(CoreError::InvalidPreset(format!(
            "max_opaque_colors {} must be in 1..=63",
            preset.max_opaque_colors
        )));
    }
    if preset.max_atlas_dim < preset.sprite_size {
        return Err(CoreError::InvalidPreset(format!(
            "max_atlas_dim {} must be >= sprite_size {}",
            preset.max_atlas_dim, preset.sprite_size
        )));
    }
    let vert_margins = preset.margin_bottom_px.saturating_add(preset.margin_top_px);
    let horiz_margins = preset.margin_side_px.saturating_mul(2);
    if vert_margins >= preset.sprite_size || horiz_margins >= preset.sprite_size {
        return Err(CoreError::InvalidPreset(
            "margins exceed sprite_size".to_string(),
        ));
    }
    Ok(())
}
