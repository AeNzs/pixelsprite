use glam::{Mat3, Mat4, Vec2, Vec3};
use pixelsprite_core::{AnimationKind, DirectionSpec, OutlineMode, RenderPreset};
use pixelsprite_mesh::MonsterMesh;
use pixelsprite_rig::{evaluate_pose, normalized_frame_t, EvaluatedPose, MonsterRig};

use crate::camera::{camera_basis, CameraBasis};

#[derive(Debug, Clone, PartialEq)]
pub struct GBuffer {
    pub width: u32,
    pub height: u32,
    pub color_base: Vec<[u8; 3]>,
    pub depth: Vec<f32>,
    pub normal: Vec<Vec3>,
    pub material_id: Vec<u16>,
    pub part_id: Vec<u16>,
    pub outline_mode: Vec<OutlineMode>,
    pub emissive: Vec<bool>,
    pub alpha: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlobalFraming {
    pub scale_px_per_unit: f32,
    pub pivot_px: [i32; 2],
    pub world_bounds_min: Vec3,
    pub world_bounds_max: Vec3,
    pub idle_height_px: f32,
    pub idle_height_ratio: f32,
    pub framing_warning: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderedFrame {
    pub animation: AnimationKind,
    pub direction: DirectionSpec,
    pub frame_index: u32,
    pub gbuffer: GBuffer,
}

pub fn compute_global_framing(
    mesh: &MonsterMesh,
    rig: &MonsterRig,
    preset: &RenderPreset,
) -> GlobalFraming {
    let cameras: Vec<CameraBasis> = preset
        .directions
        .iter()
        .map(|d| camera_basis(d.yaw_deg, preset.camera_elevation_deg))
        .collect();

    let mut world_bounds_min = Vec3::splat(f32::INFINITY);
    let mut world_bounds_max = Vec3::splat(f32::NEG_INFINITY);
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut max_abs_x = 0.0_f32;
    let mut idle_min_y = f32::INFINITY;
    let mut idle_max_y = f32::NEG_INFINITY;
    let mut saw_idle = false;
    let mut world_points = Vec::new();

    for anim in &preset.animations {
        for frame_index in 0..anim.frame_count {
            let t = normalized_frame_t(frame_index, anim.frame_count, anim.loop_anim);
            let pose = evaluate_pose(rig, anim.kind, t);

            world_points.clear();
            for (part_idx, part) in mesh.parts.iter().enumerate() {
                let world_mat = pose
                    .part_matrices
                    .get(part_idx)
                    .copied()
                    .unwrap_or(Mat4::IDENTITY);
                for v in &part.vertices {
                    let wp = world_mat.transform_point3(v.pos);
                    world_bounds_min = world_bounds_min.min(wp);
                    world_bounds_max = world_bounds_max.max(wp);
                    world_points.push(wp);
                }
            }

            for cam in &cameras {
                for &wp in &world_points {
                    let vp = cam.view_matrix.transform_point3(wp);
                    max_abs_x = max_abs_x.max(vp.x.abs());
                    min_y = min_y.min(vp.y);
                    max_y = max_y.max(vp.y);
                    if anim.kind == AnimationKind::Idle {
                        saw_idle = true;
                        idle_min_y = idle_min_y.min(vp.y);
                        idle_max_y = idle_max_y.max(vp.y);
                    }
                }
            }
        }
    }

    if !world_bounds_min.x.is_finite() {
        world_bounds_min = Vec3::ZERO;
        world_bounds_max = Vec3::ZERO;
        min_y = 0.0;
        max_y = 0.0;
    }
    if !saw_idle {
        idle_min_y = min_y;
        idle_max_y = max_y;
    }

    let sprite_size = preset.sprite_size;
    let safe_side = preset.margin_side_px.max(1) as f32;
    let safe_top = preset.margin_top_px.max(1) as f32;
    let safe_bottom = preset.margin_bottom_px.max(1) as f32;

    let avail_w = (sprite_size as f32 - 2.0 * safe_side - 1.0).max(1.0);
    let avail_h = (sprite_size as f32 - safe_top - safe_bottom - 1.0).max(1.0);

    let scale_x = avail_w / (2.0 * max_abs_x.max(1e-4));
    let scale_y = avail_h / (max_y.max(0.0) - min_y.min(0.0)).max(1e-4);
    let scale_px_per_unit = scale_x.min(scale_y);

    let mut pivot_px = [
        (sprite_size / 2) as i32,
        (sprite_size as i32) - (preset.margin_bottom_px as i32),
    ];
    let base_pivot_y = pivot_px[1];
    let max_bot_y = (sprite_size as f32 - safe_bottom) + 0.4;
    if (base_pivot_y as f32 - min_y * scale_px_per_unit) > max_bot_y {
        pivot_px[1] = (max_bot_y + min_y * scale_px_per_unit).floor() as i32;
    }

    let idle_height_px = (idle_max_y - idle_min_y).max(0.0) * scale_px_per_unit;
    let idle_height_ratio = if sprite_size > 0 {
        idle_height_px / sprite_size as f32
    } else {
        0.0
    };
    let framing_warning = if idle_height_ratio < 0.45 {
        Some(format!(
            "idle height ratio {idle_height_ratio:.3} is below 0.45 due to wide pose bounds"
        ))
    } else {
        None
    };

    GlobalFraming {
        scale_px_per_unit,
        pivot_px,
        world_bounds_min,
        world_bounds_max,
        idle_height_px,
        idle_height_ratio,
        framing_warning,
    }
}

#[derive(Clone, Copy)]
struct ProjectedVertex {
    sx: f32,
    sy: f32,
    vx: f32,
    vy: f32,
    vz: f32,
    vn: Vec3,
}

fn material_rgb_table(mesh: &MonsterMesh) -> Vec<[u8; 3]> {
    let max_id = mesh
        .materials
        .iter()
        .map(|m| m.id as usize)
        .max()
        .unwrap_or(0);
    let mut table = vec![[255, 0, 255]; max_id + 1];
    for m in &mesh.materials {
        if let Some(slot) = table.get_mut(m.id as usize) {
            *slot = m.base_rgb;
        }
    }
    table
}

pub fn rasterize_pose(
    mesh: &MonsterMesh,
    pose: &EvaluatedPose,
    camera: &CameraBasis,
    framing: &GlobalFraming,
    sprite_size: u32,
) -> GBuffer {
    let len = (sprite_size as usize).saturating_mul(sprite_size as usize);
    let mut gbuffer = GBuffer {
        width: sprite_size,
        height: sprite_size,
        color_base: vec![[0, 0, 0]; len],
        depth: vec![f32::NEG_INFINITY; len],
        normal: vec![Vec3::ZERO; len],
        material_id: vec![0; len],
        part_id: vec![u16::MAX; len],
        outline_mode: vec![OutlineMode::None; len],
        emissive: vec![false; len],
        alpha: vec![0; len],
    };

    if sprite_size == 0 {
        return gbuffer;
    }

    let mat_rgb = material_rgb_table(mesh);
    let view_mat3 = Mat3::from_mat4(camera.view_matrix);
    let scale = framing.scale_px_per_unit;
    let pivot_x = framing.pivot_px[0] as f32;
    let pivot_y = framing.pivot_px[1] as f32;
    let max_coord = (sprite_size - 1) as i32;

    let mut projected = Vec::new();

    for (part_idx, part) in mesh.parts.iter().enumerate() {
        let world_mat = pose
            .part_matrices
            .get(part_idx)
            .copied()
            .unwrap_or(Mat4::IDENTITY);
        let base_rgb = mat_rgb
            .get(part.material_id as usize)
            .copied()
            .unwrap_or([255, 0, 255]);

        let world_mat3 = Mat3::from_mat4(world_mat);
        let world_normal_mat = if world_mat3.determinant().abs() > 1e-8 {
            world_mat3.inverse().transpose()
        } else {
            world_mat3
        };
        let view_normal_mat = view_mat3 * world_normal_mat;

        projected.clear();
        projected.reserve(part.vertices.len());
        for v in &part.vertices {
            let wp = world_mat.transform_point3(v.pos);
            let vp = camera.view_matrix.transform_point3(wp);
            let vn = (view_normal_mat * v.normal).normalize_or_zero();
            projected.push(ProjectedVertex {
                sx: pivot_x + vp.x * scale,
                sy: pivot_y - vp.y * scale,
                vx: vp.x,
                vy: vp.y,
                vz: vp.z,
                vn,
            });
        }

        for tri in &part.triangles {
            let (Some(&a), Some(&b), Some(&c)) = (
                projected.get(tri.indices[0] as usize),
                projected.get(tri.indices[1] as usize),
                projected.get(tri.indices[2] as usize),
            ) else {
                continue;
            };

            let view_area2 = (b.vx - a.vx) * (c.vy - a.vy) - (b.vy - a.vy) * (c.vx - a.vx);
            if view_area2 <= 0.0 {
                continue;
            }
            let screen_area2 = (b.sx - a.sx) * (c.sy - a.sy) - (b.sy - a.sy) * (c.sx - a.sx);
            if screen_area2 >= 0.0 {
                continue;
            }

            let min_px = (a.sx.min(b.sx).min(c.sx).floor() as i32).clamp(0, max_coord);
            let max_px = (a.sx.max(b.sx).max(c.sx).ceil() as i32).clamp(0, max_coord);
            let min_py = (a.sy.min(b.sy).min(c.sy).floor() as i32).clamp(0, max_coord);
            let max_py = (a.sy.max(b.sy).max(c.sy).ceil() as i32).clamp(0, max_coord);

            if min_px > max_px || min_py > max_py {
                continue;
            }

            let inv_area = 1.0 / screen_area2;
            for py in min_py..=max_py {
                let p_y = py as f32 + 0.5;
                for px in min_px..=max_px {
                    let p = Vec2::new(px as f32 + 0.5, p_y);
                    let w0 =
                        ((c.sx - b.sx) * (p.y - b.sy) - (c.sy - b.sy) * (p.x - b.sx)) * inv_area;
                    let w1 =
                        ((a.sx - c.sx) * (p.y - c.sy) - (a.sy - c.sy) * (p.x - c.sx)) * inv_area;
                    let w2 =
                        ((b.sx - a.sx) * (p.y - a.sy) - (b.sy - a.sy) * (p.x - a.sx)) * inv_area;

                    if w0 >= -1e-5 && w1 >= -1e-5 && w2 >= -1e-5 {
                        let cw0 = w0.max(0.0);
                        let cw1 = w1.max(0.0);
                        let cw2 = w2.max(0.0);
                        let wsum = (cw0 + cw1 + cw2).max(1e-6);
                        let b0 = cw0 / wsum;
                        let b1 = cw1 / wsum;
                        let b2 = cw2 / wsum;

                        let z = b0 * a.vz + b1 * b.vz + b2 * c.vz;
                        let idx = (py as u32 * sprite_size + px as u32) as usize;
                        let cur_z = gbuffer.depth[idx];
                        let cur_part = gbuffer.part_id[idx];

                        if z > cur_z || (z == cur_z && part.part_id < cur_part) {
                            let n = (a.vn * b0 + b.vn * b1 + c.vn * b2).normalize_or_zero();
                            gbuffer.color_base[idx] = base_rgb;
                            gbuffer.depth[idx] = z;
                            gbuffer.normal[idx] = n;
                            gbuffer.material_id[idx] = part.material_id;
                            gbuffer.part_id[idx] = part.part_id;
                            gbuffer.outline_mode[idx] = part.outline;
                            gbuffer.emissive[idx] = part.emissive;
                            gbuffer.alpha[idx] = 255;
                        }
                    }
                }
            }
        }
    }

    gbuffer
}

pub fn render_all_frames(
    mesh: &MonsterMesh,
    rig: &MonsterRig,
    preset: &RenderPreset,
) -> (GlobalFraming, Vec<RenderedFrame>) {
    let framing = compute_global_framing(mesh, rig, preset);
    let cameras: Vec<CameraBasis> = preset
        .directions
        .iter()
        .map(|d| camera_basis(d.yaw_deg, preset.camera_elevation_deg))
        .collect();

    let total_frames: usize = preset
        .animations
        .iter()
        .map(|a| a.frame_count as usize)
        .sum::<usize>()
        * preset.directions.len();
    let mut frames = Vec::with_capacity(total_frames);

    for anim in &preset.animations {
        let poses: Vec<EvaluatedPose> = (0..anim.frame_count)
            .map(|frame_index| {
                let t = normalized_frame_t(frame_index, anim.frame_count, anim.loop_anim);
                evaluate_pose(rig, anim.kind, t)
            })
            .collect();

        for (dir, cam) in preset.directions.iter().zip(cameras.iter()) {
            for (frame_index, pose) in poses.iter().enumerate() {
                let gbuffer = rasterize_pose(mesh, pose, cam, &framing, preset.sprite_size);
                frames.push(RenderedFrame {
                    animation: anim.kind,
                    direction: dir.clone(),
                    frame_index: frame_index as u32,
                    gbuffer,
                });
            }
        }
    }

    (framing, frames)
}
