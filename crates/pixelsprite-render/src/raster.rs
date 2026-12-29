use glam::{Mat3, Mat4, Vec2, Vec3};
use pixelsprite_core::{
    AnimationKind, BoneTag, DirectionSpec, MaterialFinish, OutlineMode, RenderPreset,
};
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
    pub finish: Vec<MaterialFinish>,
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundShadowAnchor {
    pub cx: f32,
    pub cy: f32,
    pub rx: f32,
    pub ry: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderedFrame {
    pub animation: AnimationKind,
    pub direction: DirectionSpec,
    pub frame_index: u32,
    pub gbuffer: GBuffer,
    pub ground_shadow: GroundShadowAnchor,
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

    let avail_w = (sprite_size as f32 - 2.0 * safe_side - 2.0).max(1.0);
    let avail_h = (sprite_size as f32 - safe_top - safe_bottom - 2.0).max(1.0);

    let scale_x = avail_w / (2.0 * max_abs_x.max(1e-4));
    let scale_y = avail_h / (max_y.max(0.0) - min_y.min(0.0)).max(1e-4);
    let scale_px_per_unit = scale_x.min(scale_y);

    let mut pivot_px = [
        (sprite_size / 2) as i32,
        (sprite_size as i32) - (preset.margin_bottom_px as i32),
    ];
    let base_pivot_y = pivot_px[1];
    let max_bot_y = sprite_size as f32 - safe_bottom - 0.5;
    if min_y < -1e-5 && (base_pivot_y as f32 - min_y * scale_px_per_unit) > max_bot_y {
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
    rasterize_pose_with_supersample(mesh, pose, camera, framing, sprite_size, 1)
}

fn empty_gbuffer(width: u32, height: u32) -> GBuffer {
    let len = (width as usize).saturating_mul(height as usize);
    GBuffer {
        width,
        height,
        color_base: vec![[0, 0, 0]; len],
        depth: vec![f32::NEG_INFINITY; len],
        normal: vec![Vec3::ZERO; len],
        material_id: vec![0; len],
        part_id: vec![u16::MAX; len],
        outline_mode: vec![OutlineMode::None; len],
        finish: vec![MaterialFinish::Matte; len],
        emissive: vec![false; len],
        alpha: vec![0; len],
    }
}

fn downsample_gbuffer(hi: &GBuffer, sprite_size: u32, ss: u32) -> GBuffer {
    let mut out = empty_gbuffer(sprite_size, sprite_size);
    let hi_w = hi.width as usize;

    for y in 0..sprite_size {
        for x in 0..sprite_size {
            let mut max_depth = f32::NEG_INFINITY;
            let mut opaque_count = 0u32;
            let mut best_any: Option<(usize, f32, u16)> = None;
            let mut best_emissive: Option<(usize, f32, u16)> = None;
            let mut best_detail: Option<(usize, f32, u16)> = None;

            for dy in 0..ss {
                for dx in 0..ss {
                    let sx = (x * ss + dx) as usize;
                    let sy = (y * ss + dy) as usize;
                    let sidx = sy * hi_w + sx;
                    if hi.alpha[sidx] == 0 {
                        continue;
                    }
                    opaque_count += 1;
                    let d = hi.depth[sidx];
                    let pid = hi.part_id[sidx];
                    if d > max_depth {
                        max_depth = d;
                    }
                    let is_better = match best_any {
                        None => true,
                        Some((_, bd, bpid)) => d > bd || (d == bd && pid < bpid),
                    };
                    if is_better {
                        best_any = Some((sidx, d, pid));
                    }
                    if hi.emissive[sidx] {
                        let em_better = match best_emissive {
                            None => true,
                            Some((_, bd, bpid)) => d > bd || (d == bd && pid < bpid),
                        };
                        if em_better {
                            best_emissive = Some((sidx, d, pid));
                        }
                    }
                    if hi.outline_mode[sidx] == OutlineMode::None {
                        let det_better = match best_detail {
                            None => true,
                            Some((_, bd, bpid)) => d > bd || (d == bd && pid < bpid),
                        };
                        if det_better {
                            best_detail = Some((sidx, d, pid));
                        }
                    }
                }
            }

            // Majority coverage (>= 2 of 4 sub-pixels) prevents morphological dilation of silhouettes,
            // while preserving tiny emissive / OutlineMode::None details even at 1 sub-pixel hit.
            let min_coverage = (ss * ss).div_ceil(2);
            let chosen = match (best_emissive, best_detail, best_any) {
                (Some((eidx, ed, _)), _, Some(_)) if max_depth - ed <= 0.15 => Some(eidx),
                (_, Some((didx, dd, _)), Some(_)) if max_depth - dd <= 0.15 => Some(didx),
                (_, _, Some((aidx, _, _))) if opaque_count >= min_coverage => Some(aidx),
                _ => None,
            };

            if let Some(src) = chosen {
                let dst = (y * sprite_size + x) as usize;
                out.color_base[dst] = hi.color_base[src];
                out.depth[dst] = hi.depth[src];
                out.normal[dst] = hi.normal[src];
                out.material_id[dst] = hi.material_id[src];
                out.part_id[dst] = hi.part_id[src];
                out.outline_mode[dst] = hi.outline_mode[src];
                out.finish[dst] = hi.finish[src];
                out.emissive[dst] = hi.emissive[src];
                out.alpha[dst] = 255;
            }
        }
    }

    out
}

pub fn rasterize_pose_with_supersample(
    mesh: &MonsterMesh,
    pose: &EvaluatedPose,
    camera: &CameraBasis,
    framing: &GlobalFraming,
    sprite_size: u32,
    supersample: u32,
) -> GBuffer {
    let ss = supersample.clamp(1, 2);
    if sprite_size == 0 {
        return empty_gbuffer(0, 0);
    }

    let hi_size = sprite_size.saturating_mul(ss);
    let mut gbuffer = empty_gbuffer(hi_size, hi_size);

    let mat_rgb = material_rgb_table(mesh);
    let view_mat3 = Mat3::from_mat4(camera.view_matrix);
    let ss_f = ss as f32;
    let scale = framing.scale_px_per_unit * ss_f;
    let pivot_x = framing.pivot_px[0] as f32 * ss_f;
    let pivot_y = framing.pivot_px[1] as f32 * ss_f;
    let max_coord = (hi_size - 1) as i32;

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
                        let idx = (py as u32 * hi_size + px as u32) as usize;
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
                            gbuffer.finish[idx] = part.finish;
                            gbuffer.emissive[idx] = part.emissive;
                            gbuffer.alpha[idx] = 255;
                        }
                    }
                }
            }
        }
    }

    if ss > 1 {
        downsample_gbuffer(&gbuffer, sprite_size, ss)
    } else {
        gbuffer
    }
}

/// Projects the rest-pose core body footprint onto the ground plane (Y=0) for one direction.
/// Invariant: excludes wings/weapons/appendages and animation poses so shadow stays anchored.
pub fn compute_ground_shadow_anchor(
    mesh: &MonsterMesh,
    camera: &CameraBasis,
    framing: &GlobalFraming,
    sprite_size: u32,
) -> GroundShadowAnchor {
    let bounds_for = |core_only: bool| -> Option<(f32, f32, f32, f32)> {
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_z = f32::INFINITY;
        let mut max_z = f32::NEG_INFINITY;
        for part in &mesh.parts {
            if core_only
                && !matches!(
                    part.bone,
                    BoneTag::Root | BoneTag::Torso | BoneTag::LegL | BoneTag::LegR
                )
            {
                continue;
            }
            for v in &part.vertices {
                min_x = min_x.min(v.pos.x);
                max_x = max_x.max(v.pos.x);
                min_z = min_z.min(v.pos.z);
                max_z = max_z.max(v.pos.z);
            }
        }
        min_x.is_finite().then_some((min_x, max_x, min_z, max_z))
    };

    let (ground_center, hx, hz) = match bounds_for(true).or_else(|| bounds_for(false)) {
        Some((min_x, max_x, min_z, max_z)) => (
            Vec3::new((min_x + max_x) * 0.5, 0.0, (min_z + max_z) * 0.5),
            ((max_x - min_x) * 0.5).max(0.05),
            ((max_z - min_z) * 0.5).max(0.05),
        ),
        None => (Vec3::ZERO, 0.15, 0.15),
    };

    let scale = framing.scale_px_per_unit;
    let vp_center = camera.view_matrix.transform_point3(ground_center);
    let raw_cx = framing.pivot_px[0] as f32 + vp_center.x * scale;
    let raw_cy = framing.pivot_px[1] as f32 - vp_center.y * scale;

    let vx = camera.view_matrix.transform_vector3(Vec3::X * hx);
    let vz = camera.view_matrix.transform_vector3(Vec3::Z * hz);
    let rx_px = (vx.x * vx.x + vz.x * vz.x).sqrt() * scale;
    let ry_px = (vx.y * vx.y + vz.y * vz.y).sqrt() * scale;

    let w = sprite_size as f32;
    let h = sprite_size as f32;
    let max_rx = ((w - 3.0) * 0.5).min(w * 0.40).max(1.0);
    let min_rx = (w * 0.05).max(2.0).min(max_rx);
    let rx = (rx_px * 0.88).clamp(min_rx, max_rx);

    let max_ry = ((h - 3.0) * 0.5).min((h * 0.09).max(2.5)).max(1.0);
    let min_ry = (rx * 0.22).clamp(1.2, 2.5).min(max_ry);
    let ry = (ry_px * 0.85).clamp(min_ry, max_ry);

    let min_cx = 1.0 + rx;
    let max_cx = (w - 2.0 - rx).max(min_cx);
    let min_cy = 1.0 + ry;
    let max_cy = (h - 2.0 - ry).max(min_cy);

    GroundShadowAnchor {
        cx: raw_cx.clamp(min_cx, max_cx),
        cy: raw_cy.clamp(min_cy, max_cy),
        rx,
        ry,
    }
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
    let dir_shadows: Vec<GroundShadowAnchor> = cameras
        .iter()
        .map(|cam| compute_ground_shadow_anchor(mesh, cam, &framing, preset.sprite_size))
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

        for ((dir, cam), &ground_shadow) in preset
            .directions
            .iter()
            .zip(cameras.iter())
            .zip(dir_shadows.iter())
        {
            for (frame_index, pose) in poses.iter().enumerate() {
                let gbuffer = rasterize_pose_with_supersample(
                    mesh,
                    pose,
                    cam,
                    &framing,
                    preset.sprite_size,
                    preset.supersample,
                );
                frames.push(RenderedFrame {
                    animation: anim.kind,
                    direction: dir.clone(),
                    frame_index: frame_index as u32,
                    gbuffer,
                    ground_shadow,
                });
            }
        }
    }

    (framing, frames)
}
