use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::spec::{AnimationKind, OutlineStyle, ShadingMode};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DirectionSpec {
    pub name: String,
    pub yaw_deg: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AnimationPreset {
    pub kind: AnimationKind,
    pub frame_count: u32,
    pub frame_duration_ms: u32,
    pub loop_anim: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct RenderPreset {
    pub sprite_size: u32,
    pub camera_elevation_deg: f32,
    pub directions: Vec<DirectionSpec>,
    pub animations: Vec<AnimationPreset>,
    pub outline_style: OutlineStyle,
    pub single_ink_color: [u8; 3],
    pub max_opaque_colors: usize,
    pub max_atlas_dim: u32,
    pub margin_bottom_px: u32,
    pub margin_top_px: u32,
    pub margin_side_px: u32,
    pub vary_seed: bool,
    pub ground_shadow: bool,
    pub shading: ShadingMode,
    pub supersample: u32,
}

impl Default for RenderPreset {
    fn default() -> Self {
        Self {
            sprite_size: 64,
            camera_elevation_deg: 25.0,
            directions: default_directions_5(),
            animations: default_animations(),
            outline_style: OutlineStyle::TintedDark,
            single_ink_color: [24, 20, 32],
            max_opaque_colors: 63,
            max_atlas_dim: 2048,
            margin_bottom_px: 2,
            margin_top_px: 2,
            margin_side_px: 2,
            vary_seed: false,
            ground_shadow: true,
            shading: ShadingMode::Toon3Dither,
            supersample: 2,
        }
    }
}

impl RenderPreset {
    pub fn sidescroller() -> Self {
        Self {
            camera_elevation_deg: 8.0,
            directions: default_directions_1_side(),
            animations: default_sidescroller_animations(),
            ground_shadow: false,
            ..Self::default()
        }
    }
}

pub fn default_directions_1_side() -> Vec<DirectionSpec> {
    vec![DirectionSpec {
        name: "side".to_string(),
        yaw_deg: 90.0,
    }]
}

pub fn default_directions_5() -> Vec<DirectionSpec> {
    vec![
        DirectionSpec {
            name: "front".to_string(),
            yaw_deg: 0.0,
        },
        DirectionSpec {
            name: "front_diag".to_string(),
            yaw_deg: 45.0,
        },
        DirectionSpec {
            name: "side".to_string(),
            yaw_deg: 90.0,
        },
        DirectionSpec {
            name: "back_diag".to_string(),
            yaw_deg: 135.0,
        },
        DirectionSpec {
            name: "back".to_string(),
            yaw_deg: 180.0,
        },
    ]
}

pub fn default_directions_8() -> Vec<DirectionSpec> {
    vec![
        DirectionSpec {
            name: "front".to_string(),
            yaw_deg: 0.0,
        },
        DirectionSpec {
            name: "front_diag".to_string(),
            yaw_deg: 45.0,
        },
        DirectionSpec {
            name: "side".to_string(),
            yaw_deg: 90.0,
        },
        DirectionSpec {
            name: "back_diag".to_string(),
            yaw_deg: 135.0,
        },
        DirectionSpec {
            name: "back".to_string(),
            yaw_deg: 180.0,
        },
        DirectionSpec {
            name: "back_diag_r".to_string(),
            yaw_deg: 225.0,
        },
        DirectionSpec {
            name: "side_r".to_string(),
            yaw_deg: 270.0,
        },
        DirectionSpec {
            name: "front_diag_r".to_string(),
            yaw_deg: 315.0,
        },
    ]
}

pub fn default_animations() -> Vec<AnimationPreset> {
    vec![
        AnimationPreset {
            kind: AnimationKind::Idle,
            frame_count: 4,
            frame_duration_ms: 200,
            loop_anim: true,
        },
        AnimationPreset {
            kind: AnimationKind::Walk,
            frame_count: 4,
            frame_duration_ms: 130,
            loop_anim: true,
        },
        AnimationPreset {
            kind: AnimationKind::Attack,
            frame_count: 4,
            frame_duration_ms: 100,
            loop_anim: false,
        },
        AnimationPreset {
            kind: AnimationKind::Hit,
            frame_count: 2,
            frame_duration_ms: 120,
            loop_anim: false,
        },
        AnimationPreset {
            kind: AnimationKind::Death,
            frame_count: 4,
            frame_duration_ms: 160,
            loop_anim: false,
        },
        AnimationPreset {
            kind: AnimationKind::Special,
            frame_count: 3,
            frame_duration_ms: 140,
            loop_anim: false,
        },
    ]
}

pub fn default_sidescroller_animations() -> Vec<AnimationPreset> {
    let mut anims = default_animations();
    anims.extend([
        AnimationPreset {
            kind: AnimationKind::Jump,
            frame_count: 2,
            frame_duration_ms: 140,
            loop_anim: false,
        },
        AnimationPreset {
            kind: AnimationKind::Fall,
            frame_count: 2,
            frame_duration_ms: 140,
            loop_anim: true,
        },
        AnimationPreset {
            kind: AnimationKind::DodgeRoll,
            frame_count: 4,
            frame_duration_ms: 75,
            loop_anim: false,
        },
        AnimationPreset {
            kind: AnimationKind::GroundSlam,
            frame_count: 3,
            frame_duration_ms: 90,
            loop_anim: false,
        },
        AnimationPreset {
            kind: AnimationKind::LedgeGrab,
            frame_count: 2,
            frame_duration_ms: 180,
            loop_anim: true,
        },
    ]);
    anims
}
