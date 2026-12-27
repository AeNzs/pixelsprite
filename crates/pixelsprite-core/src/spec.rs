use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const SCHEMA_VERSION: u32 = 1;
pub const GENERATOR_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Semantic revision of the render/export pipeline; bump when output semantics change
/// so cached `--resume` renders from older pipeline behavior are invalidated.
pub const PIPELINE_REV: u32 = 5;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("unsupported schema_version {0}; expected {SCHEMA_VERSION}")]
    UnsupportedSchemaVersion(u32),

    #[error("invalid asset id '{0}': must be 1..=64 ASCII [a-zA-Z0-9_-] and not a Windows reserved device name")]
    InvalidAssetId(String),

    #[error("palette_groups must not be empty")]
    EmptyPalette,

    #[error("invalid hex color '{0}': expected #RRGGBB")]
    InvalidHexColor(String),

    #[error("parts must not be empty")]
    EmptyParts,

    #[error("duplicate part id '{0}'")]
    DuplicatePartId(String),

    #[error("unknown material '{0}' referenced by part")]
    UnknownMaterial(String),

    #[error("invalid transform or part field: {0}")]
    InvalidTransform(String),

    #[error("invalid render preset: {0}")]
    InvalidPreset(String),

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Archetype {
    Biped,
    Quadruped,
    Flying,
    Blob,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    Sphere,
    Ellipsoid,
    Box,
    RoundedBox,
    Cylinder,
    Capsule,
    Cone,
    Torus,
    Prism,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum BoneTag {
    Root,
    Torso,
    Head,
    ArmL,
    ArmR,
    LegL,
    LegR,
    WingL,
    WingR,
    Tail,
    Eye,
    Horn,
    Weapon,
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Default,
    Serialize,
    Deserialize,
    JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum OutlineMode {
    #[default]
    Full,
    SilhouetteOnly,
    None,
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Default,
    Serialize,
    Deserialize,
    JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum OutlineStyle {
    #[default]
    TintedDark,
    SingleDarkInk,
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Default,
    Serialize,
    Deserialize,
    JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ShadingMode {
    #[default]
    Toon3Dither,
    Toon3,
    Toon5,
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Default,
    Serialize,
    Deserialize,
    JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum MaterialFinish {
    #[default]
    Matte,
    Metal,
    Glossy,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum AnimationKind {
    Idle,
    Walk,
    Attack,
    Hit,
    Death,
    Special,
    Jump,
    Fall,
    DodgeRoll,
    GroundSlam,
    LedgeGrab,
}

fn default_taper() -> [f32; 2] {
    [1.0, 1.0]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MonsterEffectRef {
    pub id: String,
    pub trigger: AnimationKind,
    pub preset: String,
    #[serde(default)]
    pub palette: Option<[String; 4]>,
    #[serde(default)]
    pub split: Option<f32>,
    #[serde(default)]
    pub cell: Option<u32>,
    #[serde(default)]
    pub frames: Option<u32>,
    #[serde(default)]
    pub fps: Option<u32>,
    #[serde(default)]
    pub scale: Option<f32>,
    #[serde(default)]
    pub seed: Option<u64>,
    #[serde(default)]
    pub outline: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MonsterSpec {
    pub schema_version: u32,
    pub id: String,
    pub archetype: Archetype,
    #[serde(default)]
    pub seed: u64,
    pub palette_groups: BTreeMap<String, String>,
    #[serde(default)]
    pub material_finishes: BTreeMap<String, MaterialFinish>,
    pub parts: Vec<PartSpec>,
    #[serde(default)]
    pub effects: Vec<MonsterEffectRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PartSpec {
    pub id: String,
    pub shape: ShapeKind,
    pub bone: BoneTag,
    pub pos: [f32; 3],
    #[serde(default)]
    pub rot: [f32; 3],
    pub size: [f32; 3],
    pub mat: String,
    #[serde(default)]
    pub mirror_x: bool,
    #[serde(default)]
    pub outline: OutlineMode,
    #[serde(default)]
    pub pivot_override: Option<[f32; 3]>,
    #[serde(default)]
    pub emissive: bool,
    #[serde(default = "default_taper")]
    pub taper: [f32; 2],
    #[serde(default)]
    pub bend: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WeaponAttachmentSpec {
    pub schema_version: u32,
    pub id: String,
    pub palette_groups: BTreeMap<String, String>,
    #[serde(default)]
    pub material_finishes: BTreeMap<String, MaterialFinish>,
    pub parts: Vec<PartSpec>,
}
