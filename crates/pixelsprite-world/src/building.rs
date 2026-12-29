use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Vec3};
use image::{Rgba, RgbaImage};
use pixelsprite_core::{
    AnimationKind, Archetype, BoneTag, DirectionSpec, MonsterSpec, RenderPreset, SCHEMA_VERSION,
};
use pixelsprite_mesh::build_monster_mesh;
use pixelsprite_pixel::{quantize_global_palette_with_protected, shade_and_outline, PixelFrame};
use pixelsprite_render::{camera_basis, compute_global_framing, rasterize_pose_with_supersample};
use pixelsprite_rig::{build_rig, EvaluatedPose};

use crate::spec::{BuildingAnimStyle, BuildingSpec, WorldError};

#[derive(Debug, Clone)]
pub struct BuildingRenderResult {
    pub id: String,
    pub size: u32,
    pub frames: u32,
    pub palette_colors: usize,
    pub ground_y: u32,
    pub atlas: RgbaImage,
    pub first_frame: RgbaImage,
    pub platform_tops: Vec<[f32; 3]>,
    pub door_rect: Option<[f32; 4]>,
}

fn build_pose_for_frame(
    mesh: &pixelsprite_mesh::MonsterMesh,
    style: BuildingAnimStyle,
    t: f32,
) -> EvaluatedPose {
    let s = (t * TAU).sin();
    let c = (t * TAU).cos();
    let mut part_matrices = Vec::with_capacity(mesh.parts.len());

    for part in &mesh.parts {
        let lower = part.name.to_ascii_lowercase();
        let mat = match style {
            BuildingAnimStyle::Static => Mat4::IDENTITY,
            BuildingAnimStyle::EmberFlicker => {
                if part.emissive {
                    let sc = 1.0 + 0.14 * s;
                    let pivot = part.vertices.iter().fold(Vec3::ZERO, |acc, v| acc + v.pos)
                        / part.vertices.len().max(1) as f32;
                    Mat4::from_translation(pivot + Vec3::new(0.0, 0.02 * c, 0.0))
                        * Mat4::from_scale(Vec3::splat(sc))
                        * Mat4::from_translation(-pivot)
                } else if lower.contains("smoke") || lower.contains("ash") {
                    Mat4::from_translation(Vec3::new(0.04 * s, 0.08 * t, 0.0))
                } else {
                    Mat4::IDENTITY
                }
            }
            BuildingAnimStyle::SummonPulse => {
                if lower.contains("obelisk") || lower.contains("shard") || lower.contains("crystal")
                {
                    let phase_off = if lower.contains("2") || lower.contains("mirror") {
                        FRAC_PI_2
                    } else if lower.contains("3") {
                        PI
                    } else if lower.contains("4") {
                        PI + FRAC_PI_2
                    } else {
                        0.0
                    };
                    let bob = ((t * TAU) + phase_off).sin() * 0.09;
                    Mat4::from_translation(Vec3::new(0.0, bob, 0.0))
                } else if lower.contains("core")
                    || lower.contains("vortex")
                    || lower.contains("orb")
                {
                    let pivot = part.vertices.iter().fold(Vec3::ZERO, |acc, v| acc + v.pos)
                        / part.vertices.len().max(1) as f32;
                    let sc = 1.0 + 0.18 * s;
                    Mat4::from_translation(pivot + Vec3::new(0.0, 0.05 * c, 0.0))
                        * Mat4::from_rotation_y(t * TAU)
                        * Mat4::from_scale(Vec3::splat(sc))
                        * Mat4::from_translation(-pivot)
                } else if part.bone == BoneTag::Tail
                    || lower.contains("ring")
                    || lower.contains("rune")
                {
                    let pivot = part.vertices.iter().fold(Vec3::ZERO, |acc, v| acc + v.pos)
                        / part.vertices.len().max(1) as f32;
                    Mat4::from_translation(pivot)
                        * Mat4::from_rotation_y(t * TAU * 0.5)
                        * Mat4::from_translation(-pivot)
                } else {
                    Mat4::IDENTITY
                }
            }
            BuildingAnimStyle::BannerSway => {
                if lower.contains("banner") || lower.contains("flag") || part.bone == BoneTag::WingL
                {
                    let pivot = part.vertices.iter().fold(Vec3::ZERO, |acc, v| acc + v.pos)
                        / part.vertices.len().max(1) as f32;
                    Mat4::from_translation(pivot)
                        * Mat4::from_rotation_z((12.0 * s).to_radians())
                        * Mat4::from_translation(-pivot)
                } else {
                    Mat4::IDENTITY
                }
            }
        };
        part_matrices.push(mat);
    }

    EvaluatedPose { part_matrices }
}

pub fn render_building(spec: &BuildingSpec) -> Result<BuildingRenderResult, WorldError> {
    let as_monster = MonsterSpec {
        schema_version: SCHEMA_VERSION,
        id: spec.id.clone(),
        archetype: Archetype::Blob,
        seed: 0,
        palette_groups: spec.palette_groups.clone(),
        material_finishes: spec.material_finishes.clone(),
        parts: spec.parts.clone(),
        effects: Vec::new(),
    };

    let mesh = build_monster_mesh(&as_monster)?;
    let rig = build_rig(Archetype::Blob, &mesh);
    let dir = DirectionSpec {
        name: "side".to_string(),
        yaw_deg: spec.yaw_deg,
    };
    let preset = RenderPreset {
        sprite_size: spec.size,
        camera_elevation_deg: spec.elevation_deg,
        directions: vec![dir.clone()],
        ground_shadow: false,
        margin_bottom_px: 2,
        margin_top_px: 4,
        margin_side_px: 2,
        supersample: 2,
        ..Default::default()
    };

    let framing = compute_global_framing(&mesh, &rig, &preset);
    let cam = camera_basis(dir.yaw_deg, preset.camera_elevation_deg);

    let mut protected = std::collections::BTreeSet::new();
    let mut pixel_frames = Vec::with_capacity(spec.frames as usize);

    for fi in 0..spec.frames {
        let t = fi as f32 / spec.frames.max(1) as f32;
        let pose = build_pose_for_frame(&mesh, spec.anim_style, t);
        let gb = rasterize_pose_with_supersample(&mesh, &pose, &cam, &framing, spec.size, 2);
        let rgba = shade_and_outline(&gb, &preset);
        for (idx, &is_emissive) in gb.emissive.iter().enumerate() {
            if is_emissive && rgba.get(idx).is_some_and(|p| p[3] > 0) {
                let px = rgba[idx];
                protected.insert([px[0], px[1], px[2]]);
            }
        }
        pixel_frames.push(PixelFrame {
            animation: AnimationKind::Idle,
            direction: dir.clone(),
            frame_index: fi,
            width: spec.size,
            height: spec.size,
            rgba,
        });
    }

    let protected_vec: Vec<[u8; 3]> = protected.into_iter().collect();
    let quantized = quantize_global_palette_with_protected(&protected_vec, pixel_frames, 63);

    let sz = spec.size;
    let mut atlas = RgbaImage::new(sz * spec.frames, sz);
    let mut first_frame = RgbaImage::new(sz, sz);
    let mut lowest_y = 0u32;

    for (fi, frame) in quantized.frames.iter().enumerate() {
        let ox = fi as u32 * sz;
        for y in 0..sz {
            for x in 0..sz {
                let p = frame.rgba[(y * sz + x) as usize];
                let px = Rgba(p);
                atlas.put_pixel(ox + x, y, px);
                if fi == 0 {
                    first_frame.put_pixel(x, y, px);
                    if p[3] > 0 && y > lowest_y {
                        lowest_y = y;
                    }
                }
            }
        }
    }

    Ok(BuildingRenderResult {
        id: spec.id.clone(),
        size: sz,
        frames: spec.frames,
        palette_colors: quantized.palette.len(),
        ground_y: lowest_y,
        atlas,
        first_frame,
        platform_tops: spec.platform_tops.clone(),
        door_rect: spec.door_rect,
    })
}
