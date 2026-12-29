use glam::Vec3;
use pixelsprite_core::{
    default_directions_8, parse_hex_color, DirectionSpec, MonsterEffectRef, RenderPreset,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const VFX_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum VfxError {
    #[error("core error: {0}")]
    Core(#[from] pixelsprite_core::CoreError),

    #[error("unknown VFX preset '{0}'")]
    UnknownPreset(String),

    #[error("invalid VFX spec: {0}")]
    InvalidSpec(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("image/PNG export error: {0}")]
    Image(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum VfxPlace {
    #[default]
    Caster,
    Target,
    Projectile,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum VfxLayerSpec {
    SlashArc {
        height: f32,
        tilt_deg: f32,
        radius: f32,
        inner_radius: f32,
        angle_start_deg: f32,
        angle_end_deg: f32,
        swing_time: f32,
        life: f32,
        #[serde(default)]
        noise_scale: f32,
    },
    SpikesBurst {
        count: usize,
        start_z: f32,
        end_z: f32,
        spread_x: f32,
        max_height: f32,
        run_time: f32,
        hold_time: f32,
    },
    ClumpVolume {
        count: usize,
        origin: [f32; 3],
        direction: [f32; 3],
        speed: f32,
        spread: f32,
        radius: f32,
        #[serde(default)]
        life: f32,
    },
    BeamBolt {
        start: [f32; 3],
        length: f32,
        width: f32,
        segments: usize,
        branches: usize,
        life: f32,
    },
    RingWave {
        #[serde(default)]
        center: [f32; 3],
        height: f32,
        start_radius: f32,
        end_radius: f32,
        thickness: f32,
        rise_height: f32,
        life: f32,
    },
    GroundDecal {
        start_z: f32,
        length: f32,
        width: f32,
        run_time: f32,
        hold_time: f32,
    },
    BitsEmitter {
        count: usize,
        origin: [f32; 3],
        velocity: [f32; 3],
        spread: f32,
        gravity: f32,
        size: f32,
        length: f32,
        life: f32,
        #[serde(default)]
        spawn_window: f32,
    },
}

fn default_pitch_deg() -> f32 {
    35.0
}

fn default_dots_per_unit() -> f32 {
    30.0
}

fn default_tone_threshold() -> f32 {
    0.07
}

fn default_coverage_cut() -> f32 {
    0.48
}

fn default_supersample() -> u32 {
    3
}

fn default_outline() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct VfxSpec {
    pub schema_version: u32,
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub seed: u64,
    #[serde(default)]
    pub place: VfxPlace,
    pub cell: u32,
    pub frames: u32,
    pub fps: u32,
    #[serde(default)]
    pub loop_anim: bool,
    #[serde(default = "default_pitch_deg")]
    pub pitch_deg: f32,
    #[serde(default = "default_directions_8")]
    pub directions: Vec<DirectionSpec>,
    #[serde(default = "default_dots_per_unit")]
    pub dots_per_unit: f32,
    #[serde(default)]
    pub center: [f32; 3],
    #[serde(default)]
    pub split: Option<f32>,
    #[serde(default = "default_outline")]
    pub outline: bool,
    #[serde(default = "default_tone_threshold")]
    pub tone_threshold: f32,
    #[serde(default = "default_coverage_cut")]
    pub coverage_cut: f32,
    #[serde(default = "default_supersample")]
    pub supersample: u32,
    pub palette: [String; 4],
    pub layers: Vec<VfxLayerSpec>,
}

impl VfxSpec {
    pub fn palette_rgb(&self) -> Result<[Vec3; 4], VfxError> {
        let mut out = [Vec3::ZERO; 4];
        for (i, hex) in self.palette.iter().enumerate() {
            let [r, g, b] = parse_hex_color(hex)?;
            out[i] = Vec3::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
        }
        Ok(out)
    }

    pub fn time_for_frame(&self, frame_index: u32) -> f32 {
        if self.frames == 0 {
            return 0.0;
        }
        if self.loop_anim {
            frame_index as f32 / self.frames as f32
        } else {
            0.03 + frame_index as f32 / self.fps.max(1) as f32
        }
    }
}

pub fn validate_vfx_spec(spec: &VfxSpec) -> Result<(), VfxError> {
    if spec.schema_version != VFX_SCHEMA_VERSION {
        return Err(VfxError::InvalidSpec(format!(
            "unsupported schema_version {}; expected {VFX_SCHEMA_VERSION}",
            spec.schema_version
        )));
    }
    if spec.id.is_empty() || spec.id.len() > 64 {
        return Err(VfxError::InvalidSpec(format!(
            "invalid vfx id '{}'",
            spec.id
        )));
    }
    if !matches!(spec.cell, 32 | 64 | 128 | 256) {
        return Err(VfxError::InvalidSpec(format!(
            "cell {} must be one of 32, 64, 128, 256",
            spec.cell
        )));
    }
    if !(1..=32).contains(&spec.frames) {
        return Err(VfxError::InvalidSpec(format!(
            "frames {} must be in 1..=32",
            spec.frames
        )));
    }
    if spec.fps == 0 {
        return Err(VfxError::InvalidSpec("fps must be >= 1".to_string()));
    }
    if spec.directions.is_empty() {
        return Err(VfxError::InvalidSpec(
            "directions must not be empty".to_string(),
        ));
    }
    if !spec.dots_per_unit.is_finite() || spec.dots_per_unit < 4.0 {
        return Err(VfxError::InvalidSpec(format!(
            "dots_per_unit {} must be >= 4.0",
            spec.dots_per_unit
        )));
    }
    if !matches!(spec.supersample, 1..=4) {
        return Err(VfxError::InvalidSpec(format!(
            "supersample {} must be in 1..=4",
            spec.supersample
        )));
    }
    let _ = spec.palette_rgb()?;
    if spec.layers.is_empty() {
        return Err(VfxError::InvalidSpec(
            "layers must not be empty".to_string(),
        ));
    }
    Ok(())
}

#[derive(Debug, Default, Clone)]
pub struct VfxOverrides {
    pub cell: Option<u32>,
    pub frames: Option<u32>,
    pub fps: Option<u32>,
    pub scale: Option<f32>,
    pub split: Option<f32>,
    pub outline: Option<bool>,
    pub palette: Option<[String; 4]>,
    pub seed: Option<u64>,
    pub pitch_deg: Option<f32>,
    pub directions: Option<Vec<DirectionSpec>>,
}

pub fn build_preset_vfx(
    preset_name: &str,
    id: &str,
    overrides: &VfxOverrides,
) -> Result<VfxSpec, VfxError> {
    let mut spec = match preset_name {
        "slash_arc" => VfxSpec {
            schema_version: VFX_SCHEMA_VERSION,
            id: id.to_string(),
            title: "Slash Arc".to_string(),
            seed: 11,
            place: VfxPlace::Caster,
            cell: 128,
            frames: 8,
            fps: 20,
            loop_anim: false,
            pitch_deg: 35.0,
            directions: default_directions_8(),
            dots_per_unit: 30.0,
            center: [0.0, 0.72, 0.05],
            split: Some(0.85),
            outline: true,
            tone_threshold: 0.06,
            coverage_cut: 0.45,
            supersample: 3,
            palette: [
                "#45081a".to_string(),
                "#cc1421".to_string(),
                "#ff6b33".to_string(),
                "#fff2c2".to_string(),
            ],
            layers: vec![
                VfxLayerSpec::SlashArc {
                    height: 0.85,
                    tilt_deg: -6.0,
                    radius: 1.55,
                    inner_radius: 0.55,
                    angle_start_deg: 118.0,
                    angle_end_deg: -112.0,
                    swing_time: 0.16,
                    life: 0.56,
                    noise_scale: 5.0,
                },
                VfxLayerSpec::BitsEmitter {
                    count: 14,
                    origin: [0.0, 0.88, 1.05],
                    velocity: [0.0, 0.5, 1.9],
                    spread: 1.7,
                    gravity: 4.5,
                    size: 0.055,
                    length: 0.18,
                    life: 0.28,
                    spawn_window: 0.12,
                },
            ],
        },
        "flame_breath" => VfxSpec {
            schema_version: VFX_SCHEMA_VERSION,
            id: id.to_string(),
            title: "Flame Breath".to_string(),
            seed: 29,
            place: VfxPlace::Caster,
            cell: 128,
            frames: 8,
            fps: 18,
            loop_anim: false,
            pitch_deg: 25.0,
            directions: default_directions_8(),
            dots_per_unit: 30.0,
            center: [0.0, 0.85, 0.72],
            split: Some(0.85),
            outline: true,
            tone_threshold: 0.065,
            coverage_cut: 0.45,
            supersample: 3,
            palette: [
                "#3b0e16".to_string(),
                "#d93218".to_string(),
                "#ff911a".to_string(),
                "#fff5a8".to_string(),
            ],
            layers: vec![
                VfxLayerSpec::ClumpVolume {
                    count: 18,
                    origin: [0.0, 1.15, 0.55],
                    direction: [0.0, -0.18, 1.0],
                    speed: 2.4,
                    spread: 0.42,
                    radius: 0.34,
                    life: 0.48,
                },
                VfxLayerSpec::BitsEmitter {
                    count: 12,
                    origin: [0.0, 1.08, 0.70],
                    velocity: [0.0, 0.4, 2.2],
                    spread: 0.9,
                    gravity: 2.5,
                    size: 0.052,
                    length: 0.16,
                    life: 0.36,
                    spawn_window: 0.14,
                },
            ],
        },
        "ice_spikes" => VfxSpec {
            schema_version: VFX_SCHEMA_VERSION,
            id: id.to_string(),
            title: "Ice Spikes".to_string(),
            seed: 21,
            place: VfxPlace::Caster,
            cell: 128,
            frames: 8,
            fps: 14,
            loop_anim: false,
            pitch_deg: 30.0,
            directions: default_directions_8(),
            dots_per_unit: 30.0,
            center: [0.0, 0.42, 0.62],
            split: Some(0.55),
            outline: true,
            tone_threshold: 0.06,
            coverage_cut: 0.46,
            supersample: 3,
            palette: [
                "#1c3370".to_string(),
                "#4085d6".to_string(),
                "#8cdbf7".to_string(),
                "#f5ffff".to_string(),
            ],
            layers: vec![
                VfxLayerSpec::GroundDecal {
                    start_z: 0.25,
                    length: 1.45,
                    width: 0.46,
                    run_time: 0.18,
                    hold_time: 0.42,
                },
                VfxLayerSpec::SpikesBurst {
                    count: 9,
                    start_z: 0.38,
                    end_z: 1.45,
                    spread_x: 0.34,
                    max_height: 1.25,
                    run_time: 0.18,
                    hold_time: 0.46,
                },
                VfxLayerSpec::BitsEmitter {
                    count: 14,
                    origin: [0.0, 0.45, 0.95],
                    velocity: [0.0, 1.5, 0.8],
                    spread: 1.1,
                    gravity: 7.0,
                    size: 0.058,
                    length: 0.12,
                    life: 0.30,
                    spawn_window: 0.24,
                },
            ],
        },
        "thunder_thrust" => VfxSpec {
            schema_version: VFX_SCHEMA_VERSION,
            id: id.to_string(),
            title: "Thunder Thrust".to_string(),
            seed: 37,
            place: VfxPlace::Caster,
            cell: 128,
            frames: 8,
            fps: 18,
            loop_anim: false,
            pitch_deg: 25.0,
            directions: default_directions_8(),
            dots_per_unit: 30.0,
            center: [0.0, 0.92, 0.72],
            split: Some(0.85),
            outline: true,
            tone_threshold: 0.06,
            coverage_cut: 0.44,
            supersample: 3,
            palette: [
                "#1d1f59".to_string(),
                "#3b6be8".to_string(),
                "#75ebff".to_string(),
                "#ffffff".to_string(),
            ],
            layers: vec![
                VfxLayerSpec::BeamBolt {
                    start: [0.0, 1.05, 0.35],
                    length: 1.48,
                    width: 0.20,
                    segments: 7,
                    branches: 3,
                    life: 0.56,
                },
                VfxLayerSpec::RingWave {
                    center: [0.0, 0.0, 0.55],
                    height: 1.02,
                    start_radius: 0.18,
                    end_radius: 0.72,
                    thickness: 0.16,
                    rise_height: 0.0,
                    life: 0.46,
                },
                VfxLayerSpec::BitsEmitter {
                    count: 14,
                    origin: [0.0, 1.02, 1.25],
                    velocity: [0.0, 0.4, 1.2],
                    spread: 1.8,
                    gravity: 1.5,
                    size: 0.052,
                    length: 0.18,
                    life: 0.28,
                    spawn_window: 0.16,
                },
            ],
        },
        "nature_bloom" => VfxSpec {
            schema_version: VFX_SCHEMA_VERSION,
            id: id.to_string(),
            title: "Nature Bloom".to_string(),
            seed: 43,
            place: VfxPlace::Caster,
            cell: 128,
            frames: 8,
            fps: 16,
            loop_anim: false,
            pitch_deg: 28.0,
            directions: default_directions_8(),
            dots_per_unit: 30.0,
            center: [0.0, 0.72, 0.0],
            split: Some(0.85),
            outline: true,
            tone_threshold: 0.065,
            coverage_cut: 0.45,
            supersample: 3,
            palette: [
                "#153d22".to_string(),
                "#32964a".to_string(),
                "#9ad955".to_string(),
                "#fff18a".to_string(),
            ],
            layers: vec![
                VfxLayerSpec::RingWave {
                    center: [0.0, 0.0, 0.0],
                    height: 0.22,
                    start_radius: 0.35,
                    end_radius: 1.38,
                    thickness: 0.26,
                    rise_height: 0.45,
                    life: 0.60,
                },
                VfxLayerSpec::ClumpVolume {
                    count: 12,
                    origin: [0.0, 0.55, 0.0],
                    direction: [0.0, 1.0, 0.0],
                    speed: 1.2,
                    spread: 1.2,
                    radius: 0.24,
                    life: 0.50,
                },
                VfxLayerSpec::BitsEmitter {
                    count: 14,
                    origin: [0.0, 0.42, 0.0],
                    velocity: [0.0, 1.7, 0.0],
                    spread: 1.5,
                    gravity: 1.2,
                    size: 0.056,
                    length: 0.10,
                    life: 0.42,
                    spawn_window: 0.14,
                },
            ],
        },
        "earth_slam" => VfxSpec {
            schema_version: VFX_SCHEMA_VERSION,
            id: id.to_string(),
            title: "Earth Slam".to_string(),
            seed: 53,
            place: VfxPlace::Caster,
            cell: 128,
            frames: 8,
            fps: 16,
            loop_anim: false,
            pitch_deg: 28.0,
            directions: default_directions_8(),
            dots_per_unit: 30.0,
            center: [0.0, 0.45, 0.65],
            split: Some(0.55),
            outline: true,
            tone_threshold: 0.065,
            coverage_cut: 0.46,
            supersample: 3,
            palette: [
                "#2e231c".to_string(),
                "#7a583b".to_string(),
                "#db8e2e".to_string(),
                "#ffe67a".to_string(),
            ],
            layers: vec![
                VfxLayerSpec::GroundDecal {
                    start_z: 0.25,
                    length: 1.48,
                    width: 0.56,
                    run_time: 0.16,
                    hold_time: 0.44,
                },
                VfxLayerSpec::RingWave {
                    center: [0.0, 0.0, 0.85],
                    height: 0.08,
                    start_radius: 0.25,
                    end_radius: 0.92,
                    thickness: 0.28,
                    rise_height: 0.12,
                    life: 0.54,
                },
                VfxLayerSpec::SpikesBurst {
                    count: 7,
                    start_z: 0.55,
                    end_z: 1.45,
                    spread_x: 0.48,
                    max_height: 0.88,
                    run_time: 0.14,
                    hold_time: 0.44,
                },
                VfxLayerSpec::BitsEmitter {
                    count: 16,
                    origin: [0.0, 0.28, 0.85],
                    velocity: [0.0, 2.2, 0.6],
                    spread: 1.6,
                    gravity: 9.0,
                    size: 0.072,
                    length: 0.11,
                    life: 0.38,
                    spawn_window: 0.08,
                },
            ],
        },
        "poison_orb" => VfxSpec {
            schema_version: VFX_SCHEMA_VERSION,
            id: id.to_string(),
            title: "Poison Orb".to_string(),
            seed: 67,
            place: VfxPlace::Projectile,
            cell: 64,
            frames: 8,
            fps: 14,
            loop_anim: true,
            pitch_deg: 25.0,
            directions: default_directions_8(),
            dots_per_unit: 30.0,
            center: [0.0, 0.45, 0.0],
            split: None,
            outline: true,
            tone_threshold: 0.065,
            coverage_cut: 0.45,
            supersample: 3,
            palette: [
                "#1e0f2e".to_string(),
                "#47a638".to_string(),
                "#a5f04a".to_string(),
                "#f4ffba".to_string(),
            ],
            layers: vec![
                VfxLayerSpec::ClumpVolume {
                    count: 10,
                    origin: [0.0, 0.45, 0.10],
                    direction: [0.0, 0.0, -1.0],
                    speed: 0.72,
                    spread: 0.18,
                    radius: 0.24,
                    life: 1.0,
                },
                VfxLayerSpec::RingWave {
                    center: [0.0, 0.0, 0.0],
                    height: 0.45,
                    start_radius: 0.22,
                    end_radius: 0.46,
                    thickness: 0.08,
                    rise_height: 0.0,
                    life: 1.0,
                },
            ],
        },
        "arcane_ring" => VfxSpec {
            schema_version: VFX_SCHEMA_VERSION,
            id: id.to_string(),
            title: "Arcane Ring".to_string(),
            seed: 79,
            place: VfxPlace::Caster,
            cell: 128,
            frames: 8,
            fps: 16,
            loop_anim: false,
            pitch_deg: 28.0,
            directions: default_directions_8(),
            dots_per_unit: 30.0,
            center: [0.0, 0.72, 0.0],
            split: Some(0.85),
            outline: true,
            tone_threshold: 0.06,
            coverage_cut: 0.45,
            supersample: 3,
            palette: [
                "#241047".to_string(),
                "#6d35d9".to_string(),
                "#b882ff".to_string(),
                "#fff0ff".to_string(),
            ],
            layers: vec![
                VfxLayerSpec::RingWave {
                    center: [0.0, 0.0, 0.0],
                    height: 0.30,
                    start_radius: 0.36,
                    end_radius: 1.44,
                    thickness: 0.26,
                    rise_height: 0.90,
                    life: 0.62,
                },
                VfxLayerSpec::RingWave {
                    center: [0.0, 0.0, 0.0],
                    height: 0.90,
                    start_radius: 0.48,
                    end_radius: 1.24,
                    thickness: 0.22,
                    rise_height: -0.35,
                    life: 0.60,
                },
                VfxLayerSpec::BitsEmitter {
                    count: 14,
                    origin: [0.0, 0.52, 0.0],
                    velocity: [0.0, 1.8, 0.0],
                    spread: 1.6,
                    gravity: 0.5,
                    size: 0.056,
                    length: 0.14,
                    life: 0.42,
                    spawn_window: 0.12,
                },
            ],
        },
        other => return Err(VfxError::UnknownPreset(other.to_string())),
    };

    if let Some(cell) = overrides.cell {
        let base_cell = spec.cell as f32;
        spec.cell = cell;
        // Scale dots_per_unit proportionally so framing stays consistent when rendering
        // a 128-sized preset into a 64-px cell (or vice versa).
        spec.dots_per_unit *= cell as f32 / base_cell;
    }
    if let Some(frames) = overrides.frames {
        spec.frames = frames;
    }
    if let Some(fps) = overrides.fps {
        spec.fps = fps;
    }
    if let Some(scale) = overrides.scale {
        spec.dots_per_unit *= scale;
    }
    if let Some(split) = overrides.split {
        spec.split = Some(split);
    }
    if let Some(outline) = overrides.outline {
        spec.outline = outline;
    }
    if let Some(pal) = &overrides.palette {
        spec.palette = pal.clone();
    }
    if let Some(seed) = overrides.seed {
        spec.seed = seed;
    }
    if let Some(pitch) = overrides.pitch_deg {
        spec.pitch_deg = pitch;
    }
    if let Some(dirs) = &overrides.directions {
        spec.directions = dirs.clone();
    }

    validate_vfx_spec(&spec)?;
    Ok(spec)
}

pub fn spec_from_monster_effect(
    eff: &MonsterEffectRef,
    preset: &RenderPreset,
) -> Result<VfxSpec, VfxError> {
    let overrides = VfxOverrides {
        cell: Some(eff.cell.unwrap_or(preset.sprite_size)),
        frames: eff.frames.or(Some(8)),
        fps: eff.fps.or(Some(16)),
        scale: eff.scale,
        split: eff.split,
        outline: eff.outline.or(Some(true)),
        palette: eff.palette.clone(),
        seed: eff.seed,
        pitch_deg: Some(preset.camera_elevation_deg),
        directions: Some(preset.directions.clone()),
    };
    build_preset_vfx(&eff.preset, &eff.id, &overrides)
}
