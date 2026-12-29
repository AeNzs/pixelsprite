use std::f32::consts::{PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3};
use pixelsprite_core::DirectionSpec;
use rayon::prelude::*;

use crate::dotize::{
    build_sel_out_colors, clean_cell, lint_cell, merge_colors, outline_cell, sample_cell,
};
use crate::noise::{clamp01, ease_out, fbm, fbm_periodic, lerp, ramp4, smoothstep, Mulberry32};
use crate::spec::{VfxLayerSpec, VfxSpec};

#[derive(Debug, Clone)]
pub struct VfxBakedSheet {
    pub cell: usize,
    pub frames: usize,
    pub directions: Vec<DirectionSpec>,
    pub pivots: Vec<[i32; 2]>,
    pub colors: Vec<[u8; 3]>,
    pub cells: Vec<Vec<i16>>,
    pub front_masks: Option<Vec<Vec<bool>>>,
    pub stray_dots: usize,
    pub crumbs: usize,
    pub clipped_frames: usize,
    pub empty_frames: usize,
    pub dots_per_frame: Vec<usize>,
}

struct FrameCanvas {
    side: usize,
    half: f32,
    view: Mat4,
    center_view: Vec3,
    axis_view_z: f32,
    /// Premultiplied linear-display RGBA (`0..255` stored as `f32` for clean blending).
    rgba: Vec<[f32; 4]>,
    depth: Vec<f32>,
    depth_bias: f32,
    /// Optional per-pixel front/back depth accumulation for `split`.
    front_cov: Vec<f32>,
    back_cov: Vec<f32>,
    use_split: bool,
    pal: [Vec3; 4],
}

impl FrameCanvas {
    fn new(
        side: usize,
        half: f32,
        view: Mat4,
        center_view: Vec3,
        axis_view_z: f32,
        use_split: bool,
        pal: [Vec3; 4],
    ) -> Self {
        let len = side * side;
        Self {
            side,
            half,
            view,
            center_view,
            axis_view_z,
            rgba: vec![[0.0; 4]; len],
            depth: vec![f32::NEG_INFINITY; len],
            depth_bias: 0.0,
            front_cov: if use_split {
                vec![0.0; len]
            } else {
                Vec::new()
            },
            back_cov: if use_split {
                vec![0.0; len]
            } else {
                Vec::new()
            },
            use_split,
            pal,
        }
    }

    #[inline]
    fn project(&self, world: Vec3) -> (f32, f32, f32) {
        let v = self.view.transform_point3(world);
        let nx = (v.x - self.center_view.x) / self.half;
        let ny = (v.y - self.center_view.y) / self.half;
        let sx = (nx * 0.5 + 0.5) * self.side as f32;
        let sy = (0.5 - ny * 0.5) * self.side as f32;
        (sx, sy, v.z)
    }

    #[inline]
    fn write_opaque(&mut self, idx: usize, vz: f32, col: Vec3) {
        let z = vz + self.depth_bias;
        if z < self.depth[idx] {
            return;
        }
        self.depth[idx] = z;
        let r = clamp01(col.x) * 255.0;
        let g = clamp01(col.y) * 255.0;
        let b = clamp01(col.z) * 255.0;
        self.rgba[idx] = [r, g, b, 255.0];
        if self.use_split {
            if vz >= self.axis_view_z {
                self.front_cov[idx] = self.front_cov[idx].max(255.0);
            } else {
                self.back_cov[idx] = self.back_cov[idx].max(255.0);
            }
        }
    }

    #[inline]
    fn write_max_heat(&mut self, idx: usize, vz: f32, col: Vec3, heat: f32) {
        let r = clamp01(col.x) * 255.0;
        let g = clamp01(col.y) * 255.0;
        let b = clamp01(col.z) * 255.0;
        let cur = &mut self.rgba[idx];
        // Blend with MaxEquation semantics so overlapping flame/magic lobes merge into one crisp mass.
        let prev_max = cur[0].max(cur[1]).max(cur[2]);
        let next_max = r.max(g).max(b);
        if cur[3] < 128.0 || next_max >= prev_max || heat > 0.72 {
            cur[0] = cur[0].max(r);
            cur[1] = cur[1].max(g);
            cur[2] = cur[2].max(b);
            cur[3] = 255.0;
            self.depth[idx] = self.depth[idx].max(vz);
        }
        if self.use_split {
            if vz >= self.axis_view_z {
                self.front_cov[idx] = self.front_cov[idx].max(255.0);
            } else {
                self.back_cov[idx] = self.back_cov[idx].max(255.0);
            }
        }
    }

    #[inline]
    fn to_u8_rgba(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.rgba.len() * 4);
        for p in &self.rgba {
            out.push(p[0].round().clamp(0.0, 255.0) as u8);
            out.push(p[1].round().clamp(0.0, 255.0) as u8);
            out.push(p[2].round().clamp(0.0, 255.0) as u8);
            out.push(p[3].round().clamp(0.0, 255.0) as u8);
        }
        out
    }

    fn downsample_front_mask(&self, cell: usize, ss: usize) -> Vec<bool> {
        let mut mask = vec![false; cell * cell];
        for y in 0..cell {
            for x in 0..cell {
                let mut f_sum = 0.0f32;
                let mut b_sum = 0.0f32;
                for j in 0..ss {
                    let sy = y * ss + j;
                    for i in 0..ss {
                        let sx = x * ss + i;
                        let idx = sy * self.side + sx;
                        f_sum += self.front_cov[idx];
                        b_sum += self.back_cov[idx];
                    }
                }
                mask[y * cell + x] = f_sum >= b_sum;
            }
        }
        mask
    }

    fn draw_tri_shaded<F>(&mut self, pts: [Vec3; 3], uvs: [Vec2; 3], mut shader: F)
    where
        F: FnMut(Vec2, Vec3) -> Option<Vec3>,
    {
        let [p0, p1, p2] = pts;
        let [uv0, uv1, uv2] = uvs;
        let (x0, y0, z0) = self.project(p0);
        let (x1, y1, z1) = self.project(p1);
        let (x2, y2, z2) = self.project(p2);

        let area = (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0);
        if area.abs() < 1e-4 {
            return;
        }
        let inv_area = 1.0 / area;

        let min_x = x0.min(x1).min(x2).floor().max(0.0) as usize;
        let max_x = x0.max(x1).max(x2).ceil().min((self.side - 1) as f32) as usize;
        let min_y = y0.min(y1).min(y2).floor().max(0.0) as usize;
        let max_y = y0.max(y1).max(y2).ceil().min((self.side - 1) as f32) as usize;
        if min_x > max_x || min_y > max_y {
            return;
        }

        let face_n_world = (p1 - p0).cross(p2 - p0).normalize_or_zero();
        let face_n_view = self
            .view
            .transform_vector3(face_n_world)
            .normalize_or_zero();

        for y in min_y..=max_y {
            let py = y as f32 + 0.5;
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let w0 = ((x1 - px) * (y2 - py) - (y1 - py) * (x2 - px)) * inv_area;
                let w1 = ((x2 - px) * (y0 - py) - (y2 - py) * (x0 - px)) * inv_area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                    continue;
                }
                let vz = w0 * z0 + w1 * z1 + w2 * z2;
                let idx = y * self.side + x;
                if vz + self.depth_bias < self.depth[idx] {
                    continue;
                }
                let uv = uv0 * w0 + uv1 * w1 + uv2 * w2;
                if let Some(col) = shader(uv, face_n_view) {
                    self.write_opaque(idx, vz, col);
                }
            }
        }
    }

    fn draw_clump_lobe(&mut self, world_pos: Vec3, radius: f32, heat: f32, seed_off: f32) {
        if radius <= 0.01 || heat <= 0.02 {
            return;
        }
        let (cx, cy, vz) = self.project(world_pos);
        let rad_px = radius / self.half * self.side as f32 * 0.5;
        if rad_px < 0.75 {
            return;
        }
        let min_x = (cx - rad_px * 1.15).floor().max(0.0) as usize;
        let max_x = (cx + rad_px * 1.15).ceil().min((self.side - 1) as f32) as usize;
        let min_y = (cy - rad_px * 1.15).floor().max(0.0) as usize;
        let max_y = (cy + rad_px * 1.15).ceil().min((self.side - 1) as f32) as usize;
        if min_x > max_x || min_y > max_y {
            return;
        }
        let inv_r = 1.0 / rad_px;
        let [a, b, c, d] = self.pal;

        for y in min_y..=max_y {
            let dy = (y as f32 + 0.5 - cy) * inv_r;
            for x in min_x..=max_x {
                let dx = (x as f32 + 0.5 - cx) * inv_r;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist > 1.12 {
                    continue;
                }
                let n = fbm(Vec2::new(dx * 2.2 + seed_off, dy * 2.2 - seed_off * 0.7));
                let body = 1.0 - dist + (n - 0.5) * 0.42;
                if body < 0.08 {
                    continue;
                }
                // Highlight shifts slightly top-left to give spherical 3D volume.
                let shade = (-dx * 0.35 - dy * 0.45) * 0.25;
                let h = clamp01(body * 0.65 + heat * 0.48 + shade - 0.08);
                let col = ramp4(a, b, c, d, h);
                let idx = y * self.side + x;
                self.write_max_heat(idx, vz + (1.0 - dist) * radius * 0.4, col, h);
            }
        }
    }

    fn draw_capsule_beam(&mut self, p0: Vec3, p1: Vec3, width: f32, heat: f32) {
        let dir = p1 - p0;
        let len = dir.length();
        if len < 1e-4 || width <= 0.01 {
            return;
        }
        let (x0, y0, z0) = self.project(p0);
        let (x1, y1, z1) = self.project(p1);
        let rad_px = (width * 0.5) / self.half * self.side as f32 * 0.5;
        let min_x = x0.min(x1).sub(rad_px + 2.0).floor().max(0.0) as usize;
        let max_x = x0
            .max(x1)
            .add(rad_px + 2.0)
            .ceil()
            .min((self.side - 1) as f32) as usize;
        let min_y = y0.min(y1).sub(rad_px + 2.0).floor().max(0.0) as usize;
        let max_y = y0
            .max(y1)
            .add(rad_px + 2.0)
            .ceil()
            .min((self.side - 1) as f32) as usize;
        if min_x > max_x || min_y > max_y {
            return;
        }

        let seg = Vec2::new(x1 - x0, y1 - y0);
        let seg_len_sq = seg.length_squared().max(1e-4);
        let [a, b, c, d] = self.pal;

        for y in min_y..=max_y {
            let py = y as f32 + 0.5;
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let t = (((px - x0) * seg.x + (py - y0) * seg.y) / seg_len_sq).clamp(0.0, 1.0);
                let proj_x = x0 + seg.x * t;
                let proj_y = y0 + seg.y * t;
                let dist = ((px - proj_x).powi(2) + (py - proj_y).powi(2)).sqrt();
                if dist > rad_px {
                    continue;
                }
                let core = 1.0 - dist / rad_px.max(1e-4);
                let h = clamp01(core * 0.72 + heat * 0.42);
                let vz = lerp(z0, z1, t);
                let col = ramp4(a, b, c, d, h);
                let idx = y * self.side + x;
                self.write_max_heat(idx, vz, col, h);
            }
        }
    }

    fn draw_octahedron(&mut self, center: Vec3, dir: Vec3, half_len: f32, half_w: f32, heat: f32) {
        if half_len <= 0.01 || half_w <= 0.01 {
            return;
        }
        let d = dir.normalize_or(Vec3::Z);
        let q = Quat::from_rotation_arc(Vec3::X, d);
        let v = [
            center + q * Vec3::new(half_len, 0.0, 0.0),
            center + q * Vec3::new(-half_len, 0.0, 0.0),
            center + q * Vec3::new(0.0, half_w, 0.0),
            center + q * Vec3::new(0.0, -half_w, 0.0),
            center + q * Vec3::new(0.0, 0.0, half_w),
            center + q * Vec3::new(0.0, 0.0, -half_w),
        ];
        let tris = [
            (0, 2, 4),
            (0, 4, 3),
            (0, 3, 5),
            (0, 5, 2),
            (1, 4, 2),
            (1, 3, 4),
            (1, 5, 3),
            (1, 2, 5),
        ];
        let [a, b, c, d_col] = self.pal;
        let light = Vec3::new(-0.55, 0.62, 0.50).normalize();
        let uv0 = Vec2::ZERO;
        for &(i0, i1, i2) in &tris {
            self.draw_tri_shaded([v[i0], v[i1], v[i2]], [uv0, uv0, uv0], |_uv, fn_view| {
                let n = if fn_view.z < 0.0 { -fn_view } else { fn_view };
                let l = n.dot(light);
                let h = clamp01(heat * 0.72 + l * 0.28);
                Some(ramp4(a, b, c, d_col, h))
            });
        }
    }

    fn draw_spike_crystal(&mut self, base: Vec3, tilt: Quat, width: f32, height: f32, flash: f32) {
        if height <= 0.02 || width <= 0.01 {
            return;
        }
        let sides = 5usize;
        let tip = base + tilt * Vec3::new(0.0, height, 0.0);
        let mid_y = height * 0.44;
        let mut ring_mid = Vec::with_capacity(sides);
        let mut ring_bot = Vec::with_capacity(sides);
        for i in 0..sides {
            let ang = i as f32 * TAU / sides as f32;
            let (s, c) = ang.sin_cos();
            ring_mid.push(base + tilt * Vec3::new(c * width, mid_y, s * width));
            ring_bot.push(base + tilt * Vec3::new(c * width * 0.64, 0.0, s * width * 0.64));
        }

        let [a, b, c, d] = self.pal;
        let light = Vec3::new(-0.55, 0.62, 0.50).normalize();

        // Dark inner-line separation pass (BackSide-style inflated rim behind the lit crystal)
        // so overlapping spikes stay razor-sharp instead of merging into a muddy lump.
        let rim_w = width + 0.032;
        let rim_h = height + 0.038;
        let rim_tip = base + tilt * Vec3::new(0.0, rim_h, 0.0);
        let rim_mid_y = rim_h * 0.44;
        let mut rim_mid = Vec::with_capacity(sides);
        let mut rim_bot = Vec::with_capacity(sides);
        for i in 0..sides {
            let ang = i as f32 * TAU / sides as f32;
            let (s, cs) = ang.sin_cos();
            rim_mid.push(base + tilt * Vec3::new(cs * rim_w, rim_mid_y, s * rim_w));
            rim_bot.push(base + tilt * Vec3::new(cs * rim_w * 0.64, 0.0, s * rim_w * 0.64));
        }
        let rim_col = a * 0.58;
        let uv0 = Vec2::ZERO;
        // Shift rim deep enough in view space that inflated front faces never occlude
        // the crystal's own lit faces, while still framing every crystal edge cleanly.
        self.depth_bias = -0.14;
        for i in 0..sides {
            let next = (i + 1) % sides;
            self.draw_tri_shaded(
                [rim_tip, rim_mid[i], rim_mid[next]],
                [uv0, uv0, uv0],
                |_, _| Some(rim_col),
            );
            self.draw_tri_shaded(
                [rim_mid[i], rim_bot[i], rim_bot[next]],
                [uv0, uv0, uv0],
                |_, _| Some(rim_col),
            );
            self.draw_tri_shaded(
                [rim_mid[i], rim_bot[next], rim_mid[next]],
                [uv0, uv0, uv0],
                |_, _| Some(rim_col),
            );
        }
        self.depth_bias = 0.0;

        for i in 0..sides {
            let next = (i + 1) % sides;
            let p_m0 = ring_mid[i];
            let p_m1 = ring_mid[next];
            let p_b0 = ring_bot[i];
            let p_b1 = ring_bot[next];

            self.draw_tri_shaded(
                [tip, p_m0, p_m1],
                [
                    Vec2::new(0.0, 1.0),
                    Vec2::new(0.0, 0.45),
                    Vec2::new(1.0, 0.45),
                ],
                |uv, fn_view| {
                    let n = if fn_view.z < 0.0 { -fn_view } else { fn_view };
                    let l = n.dot(light);
                    let band = if l < 0.12 {
                        0.12
                    } else if l < 0.45 {
                        0.38
                    } else if l < 0.80 {
                        0.68
                    } else {
                        0.96
                    };
                    let h = clamp01(band + (uv.y - 0.45) * 0.22 + flash);
                    Some(ramp4(a, b, c, d, h))
                },
            );

            self.draw_tri_shaded(
                [p_m0, p_b0, p_b1],
                [
                    Vec2::new(0.0, 0.45),
                    Vec2::new(0.0, 0.0),
                    Vec2::new(1.0, 0.0),
                ],
                |uv, fn_view| {
                    let n = if fn_view.z < 0.0 { -fn_view } else { fn_view };
                    let l = n.dot(light);
                    let band = if l < 0.12 {
                        0.10
                    } else if l < 0.45 {
                        0.34
                    } else if l < 0.80 {
                        0.64
                    } else {
                        0.92
                    };
                    let h = clamp01(band + (uv.y - 0.45) * 0.18 + flash);
                    Some(ramp4(a, b, c, d, h))
                },
            );

            self.draw_tri_shaded(
                [p_m0, p_b1, p_m1],
                [
                    Vec2::new(0.0, 0.45),
                    Vec2::new(1.0, 0.0),
                    Vec2::new(1.0, 0.45),
                ],
                |uv, fn_view| {
                    let n = if fn_view.z < 0.0 { -fn_view } else { fn_view };
                    let l = n.dot(light);
                    let band = if l < 0.12 {
                        0.10
                    } else if l < 0.45 {
                        0.34
                    } else if l < 0.80 {
                        0.64
                    } else {
                        0.92
                    };
                    let h = clamp01(band + (uv.y - 0.45) * 0.18 + flash);
                    Some(ramp4(a, b, c, d, h))
                },
            );
        }
    }
}

trait FloatAddSub {
    fn sub(self, v: f32) -> f32;
    fn add(self, v: f32) -> f32;
}

impl FloatAddSub for f32 {
    #[inline]
    fn sub(self, v: f32) -> f32 {
        self - v
    }
    #[inline]
    fn add(self, v: f32) -> f32 {
        self + v
    }
}

fn camera_view_snapped(
    yaw_deg: f32,
    pitch_deg: f32,
    center: Vec3,
    dpu: f32,
) -> (Mat4, Vec3, [i32; 2], f32) {
    let yaw = yaw_deg.to_radians();
    let el = pitch_deg.to_radians();
    let dir = Vec3::new(yaw.sin() * el.cos(), el.sin(), yaw.cos() * el.cos()).normalize();
    let view = Mat4::look_to_rh(Vec3::ZERO, -dir, Vec3::Y);

    let origin_v = view.transform_point3(Vec3::ZERO);
    let mut center_v = view.transform_point3(center);
    let snap_x = (origin_v.x * dpu).round() / dpu - origin_v.x;
    let snap_y = (origin_v.y * dpu).round() / dpu - origin_v.y;
    center_v.x -= snap_x;
    center_v.y -= snap_y;
    (view, center_v, [0, 0], 0.0)
}

fn render_layer(
    canvas: &mut FrameCanvas,
    layer: &VfxLayerSpec,
    t: f32,
    seed: u64,
    loop_anim: bool,
) {
    let [a, b, c, d] = canvas.pal;
    match *layer {
        VfxLayerSpec::SlashArc {
            height,
            tilt_deg,
            radius,
            inner_radius,
            angle_start_deg,
            angle_end_deg,
            swing_time,
            life,
            noise_scale,
        } => {
            let head = ease_out(t / swing_time.max(0.01), 2.0);
            let fade = clamp01((t - swing_time) / (life - swing_time).max(0.01));
            let n_scale = if noise_scale > 0.1 { noise_scale } else { 5.0 };
            let tilt = Quat::from_rotation_x(tilt_deg.to_radians());
            let base_y = Vec3::new(0.0, height, 0.0);

            let nu = 44usize;
            let nv = 5usize;
            let a0 = angle_start_deg.to_radians();
            let a1 = angle_end_deg.to_radians();
            let r_outer = radius + 0.04;

            for i in 0..nu {
                let f0 = i as f32 / nu as f32;
                let f1 = (i + 1) as f32 / nu as f32;
                if f0 > head {
                    continue;
                }
                let ang0 = lerp(a0, a1, f0);
                let ang1 = lerp(a0, a1, f1);
                // Angle 0 aligns with +Z (forward in pixelsprite coordinates).
                let dir0 = Vec3::new(ang0.sin(), 0.0, ang0.cos());
                let dir1 = Vec3::new(ang1.sin(), 0.0, ang1.cos());

                for j in 0..nv {
                    let r0 = lerp(inner_radius, r_outer, j as f32 / nv as f32);
                    let r1 = lerp(inner_radius, r_outer, (j + 1) as f32 / nv as f32);
                    let p00 = base_y + tilt * (dir0 * r0);
                    let p10 = base_y + tilt * (dir1 * r0);
                    let p01 = base_y + tilt * (dir0 * r1);
                    let p11 = base_y + tilt * (dir1 * r1);

                    let uv00 = Vec2::new(f0, r0);
                    let uv10 = Vec2::new(f1, r0);
                    let uv01 = Vec2::new(f0, r1);
                    let uv11 = Vec2::new(f1, r1);

                    let mut shade = |uv: Vec2, _n: Vec3| -> Option<Vec3> {
                        let f = uv.x;
                        let back = head - f;
                        if back < 0.0 {
                            return None;
                        }
                        let k = clamp01(f / head.max(0.001));
                        let dist_edge = radius - uv.y;
                        if dist_edge < 0.0 {
                            return None;
                        }
                        let w = lerp(0.05, 1.02, k.powf(1.15))
                            * lerp(1.0, 0.42, fade)
                            * clamp01(back / 0.05 + 0.12).sqrt();
                        let flow = fbm(Vec2::new(f * n_scale - t * 7.0, uv.y * 5.5));
                        let x = dist_edge / w.max(0.001);
                        let mut body = 1.0 - x + (flow - 0.5) * 1.25 * smoothstep(0.12, 0.75, x);
                        body -= smoothstep(0.0, 0.75, fade * 1.5 - f * 0.75) * 1.15
                            + fade * (1.0 - flow) * 0.9;
                        if body < 0.0 || w < 0.05 {
                            return None;
                        }
                        let hot = (-back * 3.2).exp() * (1.0 - fade);
                        let edge = smoothstep(0.17, 0.03, dist_edge)
                            * smoothstep(0.12, 0.55, k)
                            * (1.0 - fade * 0.8);
                        let h = clamp01(
                            body * 0.52 + (flow - 0.45) * 0.5 + hot * 0.34 + edge * 0.62
                                - fade * 0.18,
                        );
                        Some(ramp4(a, b, c, d, h))
                    };

                    canvas.draw_tri_shaded([p00, p10, p01], [uv00, uv10, uv01], &mut shade);
                    canvas.draw_tri_shaded([p10, p11, p01], [uv10, uv11, uv01], &mut shade);
                }
            }
        }
        VfxLayerSpec::SpikesBurst {
            count,
            start_z,
            end_z,
            spread_x,
            max_height,
            run_time,
            hold_time,
        } => {
            let mut rng = Mulberry32::new(seed ^ 0xA511);
            for i in 0..count {
                let f = if count <= 1 {
                    0.5
                } else {
                    i as f32 / (count - 1) as f32
                };
                let z = lerp(start_z, end_z, f) + rng.range(-0.08, 0.08);
                let side_sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                let x = if i % 3 == 0 {
                    side_sign * rng.range(0.03, 0.12)
                } else {
                    side_sign * rng.range(0.14, spread_x)
                };
                let h_full = max_height * lerp(0.55, 1.08, f) * rng.range(0.72, 1.08);
                let w_full = 0.11 + 0.11 * h_full;
                let tilt_x = rng.range(0.08, 0.24);
                let tilt_z = -side_sign * rng.range(0.04, 0.24);
                let born = f * run_time;
                let end = hold_time + f * 0.10;

                let q = t - born;
                if q < 0.0 || t >= end {
                    continue;
                }
                let rise =
                    ease_out(q / 0.07, 3.0) * (1.0 + 0.12 * (-q * 18.0).exp() * (q * 60.0).sin());
                let scale_y = rise.max(0.0);
                let scale_xz = (scale_y * 1.2).min(1.0);
                let flash =
                    (if q < 0.06 { 0.35 } else { 0.0 }) + (if end - t < 0.05 { 0.40 } else { 0.0 });
                let tilt =
                    Quat::from_euler(glam::EulerRot::XYZ, tilt_x, rng.range(0.0, TAU), tilt_z);
                canvas.draw_spike_crystal(
                    Vec3::new(x, 0.0, z),
                    tilt,
                    w_full * scale_xz,
                    h_full * scale_y,
                    flash,
                );
            }
        }
        VfxLayerSpec::ClumpVolume {
            count,
            origin,
            direction,
            speed,
            spread,
            radius,
            life,
        } => {
            let mut rng = Mulberry32::new(seed ^ 0x3C71);
            let o = Vec3::from_array(origin);
            let dir = Vec3::from_array(direction).normalize_or(Vec3::Z);
            let eff_life = if life > 0.01 { life } else { 0.5 };

            for i in 0..count {
                let jitter = Vec3::new(
                    rng.range(-spread, spread),
                    rng.range(-spread * 0.65, spread * 0.85),
                    rng.range(-spread * 0.6, spread * 0.6),
                );
                let phase = if loop_anim {
                    ((i as f32 / count.max(1) as f32) + t).fract()
                } else {
                    let born = (i as f32 / count.max(1) as f32) * eff_life * 0.42;
                    let age = (t - born) / (eff_life * 0.68).max(0.05);
                    if !(0.0..=1.0).contains(&age) {
                        continue;
                    }
                    age
                };
                let vel = (dir * speed) + jitter;
                let pos = o + vel * (phase * 0.55);
                let swell = (phase * PI).sin().max(0.0).powf(0.45);
                let rad = radius * (0.45 + 0.72 * swell) * rng.range(0.75, 1.18);
                let heat = clamp01(1.15 - phase * 0.92);
                canvas.draw_clump_lobe(pos, rad, heat, i as f32 * 3.17);
            }
        }
        VfxLayerSpec::BeamBolt {
            start,
            length,
            width,
            segments,
            branches,
            life,
        } => {
            let age = clamp01(t / life.max(0.05));
            let fade = 1.0 - smoothstep(0.55, 1.0, age);
            if fade <= 0.02 {
                return;
            }
            let segs = segments.max(2);
            let mut rng = Mulberry32::new(seed ^ 0x9E37 ^ ((t * 16.0) as u64).wrapping_mul(17));
            let s0 = Vec3::from_array(start);
            let reach = lerp(0.42, 1.0, ease_out(age / 0.25, 2.0));
            let mut pts = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let f = i as f32 / segs as f32;
                let jx = if i == 0 || i == segs {
                    0.0
                } else {
                    rng.range(-0.26, 0.26)
                };
                let jy = if i == 0 || i == segs {
                    0.0
                } else {
                    rng.range(-0.18, 0.18)
                };
                pts.push(s0 + Vec3::new(jx, jy, f * length * reach));
            }
            let w_cur = width * lerp(1.15, 0.45, age);
            for pair in pts.windows(2) {
                canvas.draw_capsule_beam(pair[0], pair[1], w_cur, clamp01(1.1 - age * 0.65));
            }
            for b_idx in 0..branches {
                let anchor_i = 1 + (b_idx * (segs.saturating_sub(2).max(1)) / branches.max(1));
                let anchor = pts[anchor_i.min(pts.len() - 1)];
                let side = if b_idx % 2 == 0 { 1.0 } else { -1.0 };
                let mid = anchor
                    + Vec3::new(
                        side * rng.range(0.16, 0.34),
                        rng.range(-0.18, 0.24),
                        rng.range(0.12, 0.30),
                    );
                let tip = mid
                    + Vec3::new(
                        side * rng.range(0.14, 0.28),
                        rng.range(-0.16, 0.22),
                        rng.range(0.12, 0.26),
                    );
                canvas.draw_capsule_beam(anchor, mid, w_cur * 0.62, 0.85 * fade);
                canvas.draw_capsule_beam(mid, tip, w_cur * 0.42, 0.72 * fade);
            }
        }
        VfxLayerSpec::RingWave {
            center,
            height,
            start_radius,
            end_radius,
            thickness,
            rise_height,
            life,
        } => {
            let phase = if loop_anim {
                t.fract()
            } else {
                let p = t / life.max(0.05);
                if p > 1.0 {
                    return;
                }
                p
            };
            let prog = ease_out(phase, 2.2);
            let r_mid = lerp(start_radius, end_radius, prog);
            let fade = if loop_anim {
                0.15 * (phase * TAU).sin().abs()
            } else {
                smoothstep(0.42, 1.0, phase)
            };
            let origin =
                Vec3::from_array(center) + Vec3::new(0.0, height + rise_height * prog, 0.0);
            let thick = thickness * lerp(1.22, 0.68, phase);
            let r_in = (r_mid - thick * 0.5).max(0.04);
            let r_out = r_mid + thick * 0.5;
            let segs = 32usize;

            for i in 0..segs {
                let f0 = i as f32 / segs as f32;
                let f1 = (i + 1) as f32 / segs as f32;
                let a0 = f0 * TAU;
                let a1 = f1 * TAU;
                let d0 = Vec3::new(a0.sin(), 0.0, a0.cos());
                let d1 = Vec3::new(a1.sin(), 0.0, a1.cos());

                let p00 = origin + d0 * r_in;
                let p10 = origin + d1 * r_in;
                let p01 = origin + d0 * r_out;
                let p11 = origin + d1 * r_out;

                let uv00 = Vec2::new(f0, 0.0);
                let uv10 = Vec2::new(f1, 0.0);
                let uv01 = Vec2::new(f0, 1.0);
                let uv11 = Vec2::new(f1, 1.0);

                let mut shade = |uv: Vec2, _n: Vec3| -> Option<Vec3> {
                    let n = fbm_periodic(
                        Vec2::new(uv.x * 12.0 + phase * 1.5, uv.y * 2.5 + phase * 3.0),
                        Vec2::new(12.0, 16.0),
                    );
                    let body = 1.0 - (uv.y - 0.5).abs() * 1.75 + (n - 0.5) * 1.15 - fade * 1.25;
                    if body < 0.08 {
                        return None;
                    }
                    let h = clamp01(body * 0.72 + (n - 0.45) * 0.35 + (1.0 - phase) * 0.45);
                    Some(ramp4(a, b, c, d, h))
                };

                canvas.draw_tri_shaded([p00, p10, p01], [uv00, uv10, uv01], &mut shade);
                canvas.draw_tri_shaded([p10, p11, p01], [uv10, uv11, uv01], &mut shade);
            }
        }
        VfxLayerSpec::GroundDecal {
            start_z,
            length,
            width,
            run_time,
            hold_time,
        } => {
            let front = lerp(start_z, start_z + length, clamp01(t / run_time.max(0.05)));
            let fade = clamp01((t - hold_time) / 0.30);
            if fade >= 0.99 {
                return;
            }
            let z0 = start_z - 0.08;
            let z1 = start_z + length + 0.16;
            let p00 = Vec3::new(-width, 0.015, z0);
            let p10 = Vec3::new(width, 0.015, z0);
            let p01 = Vec3::new(-width, 0.015, z1);
            let p11 = Vec3::new(width, 0.015, z1);

            let mut shade = |uv: Vec2, _n: Vec3| -> Option<Vec3> {
                let x = (uv.x - 0.5) * 2.0 * width;
                let z = lerp(z0, z1, uv.y);
                let w = lerp(
                    width * 0.45,
                    width,
                    clamp01((z - start_z) / length.max(0.1)),
                );
                let n = fbm(Vec2::new(x * 7.0 + 3.0, z * 5.0 + 3.0));
                let mut f = 1.0 - x.abs() / w.max(0.05) + (n - 0.5) * 1.1;
                let lead = front - z - x * x * 1.8 + (n - 0.5) * 0.4;
                f = f.min(lead * 4.5).min((z - start_z) * 5.0) - fade * 1.6;
                if f < 0.12 {
                    return None;
                }
                let h = clamp01(0.14 + n * 0.45 + smoothstep(0.24, 0.0, lead) * 0.5 - fade * 0.15);
                Some(ramp4(a, b, c, d, h))
            };

            canvas.draw_tri_shaded(
                [p00, p10, p01],
                [
                    Vec2::new(0.0, 0.0),
                    Vec2::new(1.0, 0.0),
                    Vec2::new(0.0, 1.0),
                ],
                &mut shade,
            );
            canvas.draw_tri_shaded(
                [p10, p11, p01],
                [
                    Vec2::new(1.0, 0.0),
                    Vec2::new(1.0, 1.0),
                    Vec2::new(0.0, 1.0),
                ],
                &mut shade,
            );
        }
        VfxLayerSpec::BitsEmitter {
            count,
            origin,
            velocity,
            spread,
            gravity,
            size,
            length,
            life,
            spawn_window,
        } => {
            let mut rng = Mulberry32::new(seed ^ 0x517C);
            let o = Vec3::from_array(origin);
            let base_v = Vec3::from_array(velocity);
            let win = spawn_window.max(0.0);

            for _ in 0..count {
                let born = rng.range(0.0, win);
                let l_i = life * rng.range(0.68, 1.15);
                let v0 = base_v
                    + Vec3::new(
                        rng.range(-spread, spread),
                        rng.range(-spread * 0.4, spread * 0.8),
                        rng.range(-spread, spread),
                    );
                let s_i = size * rng.range(0.82, 1.25);
                let len_i = length * rng.range(0.75, 1.25);

                let q = t - born;
                if q < 0.0 || q > l_i {
                    continue;
                }
                let n = q / l_i.max(0.01);
                let mut pos = o + v0 * q;
                pos.y = (pos.y - 0.5 * gravity * q * q).max(0.04);
                let cur_v = Vec3::new(v0.x, v0.y - gravity * q, v0.z);
                let half_w = s_i * (1.0 - n * 0.45);
                let half_l = (len_i * (1.0 - n * 0.55) + 0.04) * 0.5;
                let heat = clamp01(1.0 - n * 0.72);
                canvas.draw_octahedron(pos, cur_v, half_l, half_w, heat);
            }
        }
    }
}

pub fn bake_vfx_sheet(
    spec: &VfxSpec,
    directions_override: Option<&[DirectionSpec]>,
) -> Result<VfxBakedSheet, crate::spec::VfxError> {
    crate::spec::validate_vfx_spec(spec)?;
    let dirs = directions_override.unwrap_or(&spec.directions).to_vec();
    let cell = spec.cell as usize;
    let frames = spec.frames as usize;
    let ss = spec.supersample as usize;
    let side = cell * ss;
    let dpu = spec.dots_per_unit;
    let half = cell as f32 / dpu * 0.5;
    let center = Vec3::from_array(spec.center);
    let pal = spec.palette_rgb()?;
    let use_split = spec.split.is_some();
    let split_y = spec.split.unwrap_or(0.0);

    let mut pivots = Vec::with_capacity(dirs.len());
    let mut cam_params = Vec::with_capacity(dirs.len());
    for dir in &dirs {
        let (view, center_v, _, _) = camera_view_snapped(dir.yaw_deg, spec.pitch_deg, center, dpu);
        let origin_v = view.transform_point3(Vec3::ZERO);
        let px = (cell as f32 * 0.5 + (origin_v.x - center_v.x) * dpu).round() as i32;
        let py = (cell as f32 * 0.5 - (origin_v.y - center_v.y) * dpu).round() as i32;
        let axis_z = view.transform_point3(Vec3::new(0.0, split_y, 0.0)).z;
        pivots.push([px, py]);
        cam_params.push((dir.yaw_deg, view, center_v, axis_z));
    }

    let tasks: Vec<(usize, usize)> = (0..dirs.len())
        .flat_map(|di| (0..frames).map(move |fi| (di, fi)))
        .collect();

    type SampledCell = Vec<Option<[f32; 3]>>;
    let rendered: Vec<(SampledCell, Option<Vec<bool>>)> = tasks
        .par_iter()
        .map(|&(di, fi)| {
            let (yaw_deg, base_view, center_v, axis_z) = cam_params[di];
            // Wait: we want the VFX local +Z forward to rotate WITH the character across directions!
            // Since `base_view` orbits the camera around the stationary world, keeping VFX in world space
            // (local +Z = world +Z) matches the exact camera orbit of `pixelsprite-render`!
            let _ = yaw_deg;
            let mut canvas =
                FrameCanvas::new(side, half, base_view, center_v, axis_z, use_split, pal);
            let t = spec.time_for_frame(fi as u32);
            for (li, layer) in spec.layers.iter().enumerate() {
                render_layer(
                    &mut canvas,
                    layer,
                    t,
                    spec.seed.wrapping_add((li as u64 + 1) * 97),
                    spec.loop_anim,
                );
            }
            let raw_u8 = canvas.to_u8_rgba();
            let sampled = sample_cell(&raw_u8, cell, ss, spec.coverage_cut);
            let mask = if use_split {
                Some(canvas.downsample_front_mask(cell, ss))
            } else {
                None
            };
            (sampled, mask)
        })
        .collect();

    let raw_cells: Vec<Vec<Option<[f32; 3]>>> = rendered.iter().map(|(s, _)| s.clone()).collect();
    let front_masks: Option<Vec<Vec<bool>>> = if use_split {
        Some(
            rendered
                .into_iter()
                .map(|(_, m)| m.unwrap_or_else(|| vec![true; cell * cell]))
                .collect(),
        )
    } else {
        None
    };

    let mut merged = merge_colors(&raw_cells, spec.tone_threshold);
    let mut stray_dots = 0usize;
    let mut crumbs = 0usize;
    for grid in &mut merged.cells {
        let _ = clean_cell(grid, cell, 3, 3);
        let (st, cr, _edge, _dots) = lint_cell(grid, cell, 3);
        stray_dots += st;
        crumbs += cr;
    }
    if spec.outline && !merged.labs.is_empty() {
        let dark_map = build_sel_out_colors(&mut merged.colors, &merged.labs);
        for grid in &mut merged.cells {
            outline_cell(grid, cell, &dark_map);
        }
    }

    let mut clipped_frames = 0usize;
    let mut empty_frames = 0usize;
    let mut dots_per_frame = Vec::with_capacity(merged.cells.len());

    for grid in &merged.cells {
        let (_st, _cr, edge, dots) = lint_cell(grid, cell, 3);
        if edge > 0 {
            clipped_frames += 1;
        }
        if dots == 0 {
            empty_frames += 1;
        }
        dots_per_frame.push(dots);
    }

    Ok(VfxBakedSheet {
        cell,
        frames,
        directions: dirs,
        pivots,
        colors: merged.colors,
        cells: merged.cells,
        front_masks,
        stray_dots,
        crumbs,
        clipped_frames,
        empty_frames,
        dots_per_frame,
    })
}
