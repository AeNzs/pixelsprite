use std::collections::{BTreeMap, BTreeSet};

use crate::preset::RenderPreset;
use crate::spec::{
    BoneTag, CoreError, MaterialFinish, MonsterSpec, PartSpec, WeaponAttachmentSpec, SCHEMA_VERSION,
};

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

fn validate_palette_and_finishes(
    palette_groups: &BTreeMap<String, String>,
    material_finishes: &BTreeMap<String, MaterialFinish>,
) -> Result<(), CoreError> {
    if palette_groups.is_empty() {
        return Err(CoreError::EmptyPalette);
    }
    for hex in palette_groups.values() {
        let _ = parse_hex_color(hex)?;
    }
    for mat_name in material_finishes.keys() {
        if !palette_groups.contains_key(mat_name) {
            return Err(CoreError::UnknownMaterial(mat_name.clone()));
        }
    }
    Ok(())
}

fn validate_part<'a>(
    part: &'a PartSpec,
    palette_groups: &BTreeMap<String, String>,
    seen_part_ids: &mut BTreeSet<&'a str>,
) -> Result<(), CoreError> {
    if part.id.is_empty() {
        return Err(CoreError::InvalidTransform(
            "part.id must not be empty".to_string(),
        ));
    }
    if !seen_part_ids.insert(part.id.as_str()) {
        return Err(CoreError::DuplicatePartId(part.id.clone()));
    }
    if !palette_groups.contains_key(&part.mat) {
        return Err(CoreError::UnknownMaterial(part.mat.clone()));
    }
    check_vec3_bounds(part.pos, -5.0, 5.0, "pos")?;
    check_vec3_bounds(part.rot, -360.0, 360.0, "rot")?;
    check_vec3_bounds(part.size, 0.01, 5.0, "size")?;
    for (idx, &t) in part.taper.iter().enumerate() {
        if !t.is_finite() || !(0.05..=3.0).contains(&t) {
            return Err(CoreError::InvalidTransform(format!(
                "taper[{idx}]={t} must be finite and in 0.05..=3.0"
            )));
        }
    }
    if !part.bend.is_finite() || !(-180.0..=180.0).contains(&part.bend) {
        return Err(CoreError::InvalidTransform(format!(
            "bend={} must be finite and in -180.0..=180.0",
            part.bend
        )));
    }
    if part.mirror_x && part.pos[0].abs() < 1e-4 {
        return Err(CoreError::InvalidTransform(format!(
            "part '{}' has mirror_x=true at pos.x={} (overlapping self-mirror)",
            part.id, part.pos[0]
        )));
    }
    if let Some(pivot) = part.pivot_override {
        check_vec3_bounds(pivot, -5.0, 5.0, "pivot_override")?;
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
    validate_palette_and_finishes(&spec.palette_groups, &spec.material_finishes)?;
    if spec.parts.is_empty() {
        return Err(CoreError::EmptyParts);
    }

    let mut seen_part_ids = BTreeSet::new();
    for part in &spec.parts {
        validate_part(part, &spec.palette_groups, &mut seen_part_ids)?;
    }

    let mut seen_effect_ids = BTreeSet::new();
    for eff in &spec.effects {
        if !is_valid_asset_id(&eff.id) {
            return Err(CoreError::InvalidAssetId(eff.id.clone()));
        }
        if !seen_effect_ids.insert(eff.id.to_ascii_lowercase()) {
            return Err(CoreError::InvalidTransform(format!(
                "duplicate effect id '{}'",
                eff.id
            )));
        }
        if eff.preset.trim().is_empty() {
            return Err(CoreError::InvalidTransform(format!(
                "effect '{}' preset must not be empty",
                eff.id
            )));
        }
        if let Some(pal) = &eff.palette {
            for hex in pal {
                let _ = parse_hex_color(hex)?;
            }
        }
        if let Some(cell) = eff.cell {
            if !matches!(cell, 32 | 64 | 128 | 256) {
                return Err(CoreError::InvalidPreset(format!(
                    "effect '{}' cell {cell} must be one of 32, 64, 128, 256",
                    eff.id
                )));
            }
        }
        if let Some(frames) = eff.frames {
            if !(1..=32).contains(&frames) {
                return Err(CoreError::InvalidPreset(format!(
                    "effect '{}' frames {frames} must be in 1..=32",
                    eff.id
                )));
            }
        }
        if let Some(fps) = eff.fps {
            if fps == 0 {
                return Err(CoreError::InvalidPreset(format!(
                    "effect '{}' fps must be >= 1",
                    eff.id
                )));
            }
        }
        if let Some(scale) = eff.scale {
            if !scale.is_finite() || !(0.2..=4.0).contains(&scale) {
                return Err(CoreError::InvalidTransform(format!(
                    "effect '{}' scale {scale} must be finite and in 0.2..=4.0",
                    eff.id
                )));
            }
        }
        if let Some(split) = eff.split {
            if !split.is_finite() || !(-5.0..=5.0).contains(&split) {
                return Err(CoreError::InvalidTransform(format!(
                    "effect '{}' split {split} must be finite and in -5.0..=5.0",
                    eff.id
                )));
            }
        }
    }
    Ok(())
}

/// Validates a weapon attachment spec; all parts must attach to [`BoneTag::Weapon`].
pub fn validate_weapon_spec(spec: &WeaponAttachmentSpec) -> Result<(), CoreError> {
    if spec.schema_version != SCHEMA_VERSION {
        return Err(CoreError::UnsupportedSchemaVersion(spec.schema_version));
    }
    if !is_valid_asset_id(&spec.id) {
        return Err(CoreError::InvalidAssetId(spec.id.clone()));
    }
    validate_palette_and_finishes(&spec.palette_groups, &spec.material_finishes)?;
    if spec.parts.is_empty() {
        return Err(CoreError::EmptyParts);
    }

    let mut seen_part_ids = BTreeSet::new();
    for part in &spec.parts {
        validate_part(part, &spec.palette_groups, &mut seen_part_ids)?;
        if part.bone != BoneTag::Weapon {
            return Err(CoreError::InvalidTransform(format!(
                "weapon part '{}' must use BoneTag::Weapon, got {:?}",
                part.id, part.bone
            )));
        }
    }
    Ok(())
}

/// Deterministically merges a [`WeaponAttachmentSpec`] into a [`MonsterSpec`], stripping
/// existing `BoneTag::Weapon` parts and namespacing weapon materials and part IDs with `wpn__`.
pub fn merge_weapon_attachment(
    base: &MonsterSpec,
    weapon: &WeaponAttachmentSpec,
) -> Result<MonsterSpec, CoreError> {
    validate_spec(base)?;
    validate_weapon_spec(weapon)?;

    let merged_id = format!("{}_{}", base.id, weapon.id);
    if !is_valid_asset_id(&merged_id) {
        return Err(CoreError::InvalidAssetId(merged_id));
    }

    let mut merged = base.clone();
    merged.id = merged_id;
    merged.parts.retain(|p| p.bone != BoneTag::Weapon);

    for (key, hex) in &weapon.palette_groups {
        merged
            .palette_groups
            .insert(format!("wpn__{key}"), hex.clone());
    }
    for (key, finish) in &weapon.material_finishes {
        merged
            .material_finishes
            .insert(format!("wpn__{key}"), *finish);
    }
    for part in &weapon.parts {
        let mut wpn_part = part.clone();
        wpn_part.id = format!("wpn__{}", part.id);
        wpn_part.mat = format!("wpn__{}", part.mat);
        merged.parts.push(wpn_part);
    }

    validate_spec(&merged)?;
    Ok(merged)
}

pub fn validate_preset(preset: &RenderPreset) -> Result<(), CoreError> {
    if !matches!(preset.sprite_size, 32 | 64 | 128 | 256) {
        return Err(CoreError::InvalidPreset(format!(
            "sprite_size {} must be one of 32, 64, 128, 256",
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
    if !matches!(preset.supersample, 1 | 2) {
        return Err(CoreError::InvalidPreset(format!(
            "supersample {} must be 1 or 2",
            preset.supersample
        )));
    }
    Ok(())
}
