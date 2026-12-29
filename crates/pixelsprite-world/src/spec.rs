use std::collections::{BTreeMap, BTreeSet};

use pixelsprite_core::{parse_hex_color, MaterialFinish, PartSpec};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const WORLD_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum WorldError {
    #[error("core error: {0}")]
    Core(#[from] pixelsprite_core::CoreError),

    #[error("mesh error: {0}")]
    Mesh(#[from] pixelsprite_mesh::MeshError),

    #[error("invalid world spec: {0}")]
    InvalidSpec(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("image/PNG export error: {0}")]
    Image(String),
}

fn default_parallax_width() -> u32 {
    640
}

fn default_parallax_height() -> u32 {
    360
}

fn default_tile_size() -> u32 {
    32
}

fn default_building_frames() -> u32 {
    1
}

fn default_building_size() -> u32 {
    128
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParallaxSpec {
    #[serde(default = "default_parallax_width")]
    pub width: u32,
    #[serde(default = "default_parallax_height")]
    pub height: u32,
    pub sky_ramp: [String; 4],
    pub far_color: String,
    pub mid_color: String,
    pub near_color: String,
    pub ember_color: String,
    pub moon_color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TilesetSpec {
    #[serde(default = "default_tile_size")]
    pub tile_size: u32,
    pub top_ramp: [String; 3],
    pub stone_ramp: [String; 3],
    pub wood_ramp: [String; 3],
    pub emissive_color: String,
    pub summon_color: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildingAnimStyle {
    #[default]
    Static,
    EmberFlicker,
    SummonPulse,
    BannerSway,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildingSpec {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default = "default_building_size")]
    pub size: u32,
    #[serde(default = "default_building_frames")]
    pub frames: u32,
    #[serde(default)]
    pub elevation_deg: f32,
    #[serde(default)]
    pub yaw_deg: f32,
    #[serde(default)]
    pub anim_style: BuildingAnimStyle,
    pub palette_groups: BTreeMap<String, String>,
    #[serde(default)]
    pub material_finishes: BTreeMap<String, MaterialFinish>,
    pub parts: Vec<PartSpec>,
    #[serde(default)]
    pub platform_tops: Vec<[f32; 3]>,
    #[serde(default)]
    pub door_rect: Option<[f32; 4]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenePlacement {
    pub building_id: String,
    pub x_px: i32,
    #[serde(default)]
    pub y_offset_px: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldSpec {
    pub schema_version: u32,
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub seed: u64,
    pub parallax: ParallaxSpec,
    pub tileset: TilesetSpec,
    pub buildings: Vec<BuildingSpec>,
    #[serde(default)]
    pub scene_layout: Vec<ScenePlacement>,
}

pub fn validate_world_spec(spec: &WorldSpec) -> Result<(), WorldError> {
    if spec.schema_version != WORLD_SCHEMA_VERSION {
        return Err(WorldError::InvalidSpec(format!(
            "unsupported schema_version {}; expected {WORLD_SCHEMA_VERSION}",
            spec.schema_version
        )));
    }
    if spec.id.is_empty() || spec.id.len() > 64 {
        return Err(WorldError::InvalidSpec(format!(
            "invalid world id '{}'",
            spec.id
        )));
    }
    if spec.parallax.width < 64 || spec.parallax.height < 64 {
        return Err(WorldError::InvalidSpec(
            "parallax dimensions must be >= 64x64".to_string(),
        ));
    }
    for hex in &spec.parallax.sky_ramp {
        let _ = parse_hex_color(hex)?;
    }
    for hex in [
        &spec.parallax.far_color,
        &spec.parallax.mid_color,
        &spec.parallax.near_color,
        &spec.parallax.ember_color,
        &spec.parallax.moon_color,
    ] {
        let _ = parse_hex_color(hex)?;
    }
    if !matches!(spec.tileset.tile_size, 16 | 32 | 64) {
        return Err(WorldError::InvalidSpec(format!(
            "tile_size {} must be 16, 32, or 64",
            spec.tileset.tile_size
        )));
    }
    for hex in spec
        .tileset
        .top_ramp
        .iter()
        .chain(&spec.tileset.stone_ramp)
        .chain(&spec.tileset.wood_ramp)
    {
        let _ = parse_hex_color(hex)?;
    }
    let _ = parse_hex_color(&spec.tileset.emissive_color)?;
    let _ = parse_hex_color(&spec.tileset.summon_color)?;
    if spec.buildings.is_empty() {
        return Err(WorldError::InvalidSpec(
            "buildings must not be empty".to_string(),
        ));
    }
    let mut seen_ids = BTreeSet::new();
    for b in &spec.buildings {
        if !seen_ids.insert(b.id.to_ascii_lowercase()) {
            return Err(WorldError::InvalidSpec(format!(
                "duplicate building id '{}'",
                b.id
            )));
        }
        if !matches!(b.size, 32 | 64 | 128 | 256) {
            return Err(WorldError::InvalidSpec(format!(
                "building '{}' size {} must be 32, 64, 128, or 256",
                b.id, b.size
            )));
        }
        if !(1..=8).contains(&b.frames) {
            return Err(WorldError::InvalidSpec(format!(
                "building '{}' frames {} must be in 1..=8",
                b.id, b.frames
            )));
        }
        if b.parts.is_empty() {
            return Err(WorldError::InvalidSpec(format!(
                "building '{}' parts must not be empty",
                b.id
            )));
        }
        for hex in b.palette_groups.values() {
            let _ = parse_hex_color(hex)?;
        }
    }
    for p in &spec.scene_layout {
        if !seen_ids.contains(&p.building_id.to_ascii_lowercase()) {
            return Err(WorldError::InvalidSpec(format!(
                "scene_layout references unknown building '{}'",
                p.building_id
            )));
        }
    }
    Ok(())
}
