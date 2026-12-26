use std::f32::consts::{PI, TAU};

use glam::{EulerRot, Mat4, Vec3};
use pixelsprite_core::{AnimationKind, Archetype, BoneTag};

use crate::rig::{bone_index, BoneTransform, MonsterRig, BONE_COUNT};

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluatedPose {
    pub part_matrices: Vec<Mat4>,
}

pub fn normalized_frame_t(frame_index: u32, frame_count: u32, loop_anim: bool) -> f32 {
    if frame_count <= 1 {
        return 0.0;
    }
    if loop_anim {
        (frame_index as f32 / frame_count as f32).clamp(0.0, 1.0)
    } else {
        (frame_index as f32 / (frame_count - 1) as f32).clamp(0.0, 1.0)
    }
}

fn transform_around_pivot(pivot: Vec3, tf: BoneTransform) -> Mat4 {
    let rx = tf.rotation_euler_deg.x.to_radians();
    let ry = tf.rotation_euler_deg.y.to_radians();
    let rz = tf.rotation_euler_deg.z.to_radians();
    Mat4::from_translation(pivot + tf.translation)
        * Mat4::from_euler(EulerRot::XYZ, rx, ry, rz)
        * Mat4::from_scale(tf.scale)
        * Mat4::from_translation(-pivot)
}

fn keyframe_f32(keys: &[(f32, f32)], t: f32) -> f32 {
    if keys.is_empty() {
        return 0.0;
    }
    if t <= keys[0].0 {
        return keys[0].1;
    }
    for pair in keys.windows(2) {
        let (t0, v0) = pair[0];
        let (t1, v1) = pair[1];
        if t <= t1 {
            let span = (t1 - t0).max(1e-6);
            let alpha = ((t - t0) / span).clamp(0.0, 1.0);
            return v0 + (v1 - v0) * alpha;
        }
    }
    keys[keys.len() - 1].1
}

fn keyframe_vec3(keys: &[(f32, Vec3)], t: f32) -> Vec3 {
    if keys.is_empty() {
        return Vec3::ZERO;
    }
    if t <= keys[0].0 {
        return keys[0].1;
    }
    for pair in keys.windows(2) {
        let (t0, v0) = pair[0];
        let (t1, v1) = pair[1];
        if t <= t1 {
            let span = (t1 - t0).max(1e-6);
            let alpha = ((t - t0) / span).clamp(0.0, 1.0);
            return v0.lerp(v1, alpha);
        }
    }
    keys[keys.len() - 1].1
}

#[derive(Default)]
struct PoseParams {
    bones: [BoneTransform; BONE_COUNT],
    quad_front_leg_l: BoneTransform,
    quad_front_leg_r: BoneTransform,
    quad_back_leg_l: BoneTransform,
    quad_back_leg_r: BoneTransform,
}

impl PoseParams {
    fn bone(&mut self, tag: BoneTag) -> &mut BoneTransform {
        &mut self.bones[bone_index(tag)]
    }
}

fn eval_biped(anim: AnimationKind, t: f32, p: &mut PoseParams) {
    let s = (t * TAU).sin();
    let c = (t * TAU).cos();
    let s2 = (t * 2.0 * TAU).sin();

    match anim {
        AnimationKind::Idle => {
            p.bone(BoneTag::Torso).translation = Vec3::new(0.0, 0.02 * s, 0.0);
            p.bone(BoneTag::Torso).scale =
                Vec3::new(1.0 - 0.02 * s, 1.0 + 0.03 * s, 1.0 - 0.02 * s);
            p.bone(BoneTag::Head).rotation_euler_deg = Vec3::new(3.5 * s, 0.0, 0.0);
            p.bone(BoneTag::ArmL).rotation_euler_deg = Vec3::new(6.0 * s, 0.0, 4.0);
            p.bone(BoneTag::ArmR).rotation_euler_deg = Vec3::new(-6.0 * s, 0.0, -4.0);
            p.bone(BoneTag::Tail).rotation_euler_deg = Vec3::new(0.0, 10.0 * s, 0.0);
        }
        AnimationKind::Walk => {
            p.bone(BoneTag::Root).translation = Vec3::new(0.0, 0.04 * s2.abs(), 0.0);
            p.bone(BoneTag::Torso).rotation_euler_deg = Vec3::new(5.0, 6.0 * s, 0.0);
            p.bone(BoneTag::Head).rotation_euler_deg = Vec3::new(-3.0, -4.0 * s, 0.0);
            p.bone(BoneTag::LegL).rotation_euler_deg = Vec3::new(28.0 * s, 0.0, 0.0);
            p.bone(BoneTag::LegR).rotation_euler_deg = Vec3::new(-28.0 * s, 0.0, 0.0);
            p.bone(BoneTag::ArmL).rotation_euler_deg = Vec3::new(-24.0 * s, 0.0, 4.0);
            p.bone(BoneTag::ArmR).rotation_euler_deg = Vec3::new(24.0 * s, 0.0, -4.0);
            p.bone(BoneTag::Tail).rotation_euler_deg = Vec3::new(0.0, 14.0 * s, 0.0);
        }
        AnimationKind::Attack => {
            p.bone(BoneTag::Torso).rotation_euler_deg = keyframe_vec3(
                &[
                    (0.0, Vec3::new(-8.0, -18.0, 0.0)),
                    (0.35, Vec3::new(10.0, 10.0, 0.0)),
                    (0.67, Vec3::new(16.0, 24.0, 0.0)),
                    (1.0, Vec3::new(4.0, 6.0, 0.0)),
                ],
                t,
            );
            p.bone(BoneTag::ArmR).rotation_euler_deg = keyframe_vec3(
                &[
                    (0.0, Vec3::new(-65.0, 0.0, -10.0)),
                    (0.35, Vec3::new(15.0, 0.0, -12.0)),
                    (0.67, Vec3::new(68.0, 0.0, -6.0)),
                    (1.0, Vec3::new(20.0, 0.0, -4.0)),
                ],
                t,
            );
            p.bone(BoneTag::Weapon).rotation_euler_deg = keyframe_vec3(
                &[
                    (0.0, Vec3::new(-18.0, 0.0, 0.0)),
                    (0.67, Vec3::new(35.0, 0.0, 0.0)),
                    (1.0, Vec3::new(10.0, 0.0, 0.0)),
                ],
                t,
            );
            p.bone(BoneTag::ArmL).rotation_euler_deg = keyframe_vec3(
                &[
                    (0.0, Vec3::new(15.0, 0.0, 8.0)),
                    (0.67, Vec3::new(-22.0, 0.0, 12.0)),
                    (1.0, Vec3::new(-6.0, 0.0, 6.0)),
                ],
                t,
            );
            p.bone(BoneTag::Root).translation = Vec3::new(
                0.0,
                0.0,
                keyframe_f32(&[(0.0, -0.04), (0.67, 0.08), (1.0, 0.02)], t),
            );
        }
        AnimationKind::Hit => {
            p.bone(BoneTag::Torso).rotation_euler_deg = keyframe_vec3(
                &[
                    (0.0, Vec3::new(-22.0, 0.0, 0.0)),
                    (1.0, Vec3::new(-8.0, 10.0, 0.0)),
                ],
                t,
            );
            p.bone(BoneTag::Head).rotation_euler_deg = keyframe_vec3(
                &[
                    (0.0, Vec3::new(-16.0, 0.0, 0.0)),
                    (1.0, Vec3::new(10.0, -8.0, 0.0)),
                ],
                t,
            );
            p.bone(BoneTag::ArmL).rotation_euler_deg = keyframe_vec3(
                &[
                    (0.0, Vec3::new(-10.0, 0.0, 26.0)),
                    (1.0, Vec3::new(16.0, 0.0, 10.0)),
                ],
                t,
            );
            p.bone(BoneTag::ArmR).rotation_euler_deg = keyframe_vec3(
                &[
                    (0.0, Vec3::new(-10.0, 0.0, -26.0)),
                    (1.0, Vec3::new(-12.0, 0.0, -10.0)),
                ],
                t,
            );
            p.bone(BoneTag::Root).translation = keyframe_vec3(
                &[
                    (0.0, Vec3::new(0.0, 0.03, -0.05)),
                    (1.0, Vec3::new(0.0, 0.0, -0.08)),
                ],
                t,
            );
        }
        AnimationKind::Death => {
            p.bone(BoneTag::Root).translation = Vec3::new(0.0, -0.30 * t, -0.10 * t);
            p.bone(BoneTag::Torso).rotation_euler_deg = Vec3::new(-14.0 - 70.0 * t, 0.0, 0.0);
            p.bone(BoneTag::Head).rotation_euler_deg = Vec3::new(-14.0 + 6.0 * t, 0.0, 0.0);
            p.bone(BoneTag::LegL).rotation_euler_deg = Vec3::new(72.0 * t, 0.0, 10.0 * t);
            p.bone(BoneTag::LegR).rotation_euler_deg = Vec3::new(72.0 * t, 0.0, -10.0 * t);
            p.bone(BoneTag::ArmL).rotation_euler_deg = Vec3::new(0.0, 0.0, 20.0 + 50.0 * t);
            p.bone(BoneTag::ArmR).rotation_euler_deg = Vec3::new(0.0, 0.0, -20.0 - 50.0 * t);
        }
        AnimationKind::Special => {
            p.bone(BoneTag::Root).translation = Vec3::new(
                0.0,
                keyframe_f32(&[(0.0, -0.04), (0.5, 0.12), (1.0, 0.02)], t),
                0.0,
            );
            p.bone(BoneTag::Torso).rotation_euler_deg = Vec3::new(
                keyframe_f32(&[(0.0, 14.0), (0.5, -14.0), (1.0, 4.0)], t),
                0.0,
                0.0,
            );
            p.bone(BoneTag::Head).rotation_euler_deg = Vec3::new(
                keyframe_f32(&[(0.0, 10.0), (0.5, -18.0), (1.0, 0.0)], t),
                0.0,
                0.0,
            );
            let arm_lift = keyframe_f32(&[(0.0, 10.0), (0.5, 70.0), (1.0, 25.0)], t);
            p.bone(BoneTag::ArmL).rotation_euler_deg = Vec3::new(-18.0 * c, 0.0, arm_lift);
            p.bone(BoneTag::ArmR).rotation_euler_deg = Vec3::new(-18.0 * c, 0.0, -arm_lift);
        }
    }
}

fn eval_quadruped(anim: AnimationKind, t: f32, p: &mut PoseParams) {
    let s = (t * TAU).sin();
    let c = (t * TAU).cos();
    let s2 = (t * 2.0 * TAU).sin();

    match anim {
        AnimationKind::Idle => {
            p.bone(BoneTag::Torso).scale = Vec3::new(1.0 - 0.02 * s, 1.0 + 0.03 * s, 1.0);
            p.bone(BoneTag::Head).rotation_euler_deg = Vec3::new(5.0 * s, 0.0, 0.0);
            p.bone(BoneTag::Tail).rotation_euler_deg = Vec3::new(6.0 * c, 15.0 * s, 0.0);
        }
        AnimationKind::Walk => {
            p.bone(BoneTag::Root).translation = Vec3::new(0.0, 0.03 * s2.abs(), 0.0);
            p.bone(BoneTag::Torso).rotation_euler_deg = Vec3::new(0.0, 0.0, 3.0 * s);
            p.bone(BoneTag::Head).rotation_euler_deg = Vec3::new(4.0 * c, 4.0 * s, 0.0);
            p.bone(BoneTag::Tail).rotation_euler_deg = Vec3::new(8.0 * c, -18.0 * s, 0.0);
            p.quad_front_leg_l.rotation_euler_deg = Vec3::new(26.0 * s, 0.0, 0.0);
            p.quad_back_leg_r.rotation_euler_deg = Vec3::new(26.0 * s, 0.0, 0.0);
            p.quad_front_leg_r.rotation_euler_deg = Vec3::new(-26.0 * s, 0.0, 0.0);
            p.quad_back_leg_l.rotation_euler_deg = Vec3::new(-26.0 * s, 0.0, 0.0);
        }
        AnimationKind::Attack => {
            p.bone(BoneTag::Root).translation = keyframe_vec3(
                &[
                    (0.0, Vec3::new(0.0, -0.04, -0.03)),
                    (0.5, Vec3::new(0.0, 0.08, 0.10)),
                    (1.0, Vec3::new(0.0, 0.0, 0.03)),
                ],
                t,
            );
            p.bone(BoneTag::Torso).rotation_euler_deg = keyframe_vec3(
                &[
                    (0.0, Vec3::new(12.0, 0.0, 0.0)),
                    (0.5, Vec3::new(-16.0, 0.0, 0.0)),
                    (1.0, Vec3::new(5.0, 0.0, 0.0)),
                ],
                t,
            );
            p.bone(BoneTag::Head).rotation_euler_deg = keyframe_vec3(
                &[
                    (0.0, Vec3::new(-10.0, 0.0, 0.0)),
                    (0.5, Vec3::new(20.0, 0.0, 0.0)),
                    (1.0, Vec3::new(4.0, 0.0, 0.0)),
                ],
                t,
            );
            let f_pitch = keyframe_f32(&[(0.0, -22.0), (0.5, 36.0), (1.0, 8.0)], t);
            let b_pitch = keyframe_f32(&[(0.0, 20.0), (0.5, -34.0), (1.0, -6.0)], t);
            p.quad_front_leg_l.rotation_euler_deg = Vec3::new(f_pitch, 0.0, 0.0);
            p.quad_front_leg_r.rotation_euler_deg = Vec3::new(f_pitch, 0.0, 0.0);
            p.quad_back_leg_l.rotation_euler_deg = Vec3::new(b_pitch, 0.0, 0.0);
            p.quad_back_leg_r.rotation_euler_deg = Vec3::new(b_pitch, 0.0, 0.0);
        }
        AnimationKind::Hit => {
            p.bone(BoneTag::Root).translation = keyframe_vec3(
                &[
                    (0.0, Vec3::new(0.0, 0.02, -0.06)),
                    (1.0, Vec3::new(0.0, 0.0, -0.08)),
                ],
                t,
            );
            p.bone(BoneTag::Torso).rotation_euler_deg = keyframe_vec3(
                &[
                    (0.0, Vec3::new(-14.0, 0.0, 0.0)),
                    (1.0, Vec3::new(-4.0, 12.0, 0.0)),
                ],
                t,
            );
            p.bone(BoneTag::Head).rotation_euler_deg = keyframe_vec3(
                &[
                    (0.0, Vec3::new(-20.0, 0.0, 0.0)),
                    (1.0, Vec3::new(6.0, -14.0, 0.0)),
                ],
                t,
            );
            p.quad_front_leg_l.rotation_euler_deg = Vec3::new(-12.0 * (1.0 - t), 0.0, 10.0);
            p.quad_front_leg_r.rotation_euler_deg = Vec3::new(-12.0 * (1.0 - t), 0.0, -10.0);
        }
        AnimationKind::Death => {
            p.bone(BoneTag::Root).translation = Vec3::new(0.0, -0.22 * t, 0.0);
            p.bone(BoneTag::Torso).rotation_euler_deg = Vec3::new(0.0, 0.0, 15.0 + 62.0 * t);
            p.bone(BoneTag::Head).rotation_euler_deg = Vec3::new(22.0 * t, 0.0, 0.0);
            p.bone(BoneTag::Tail).rotation_euler_deg = Vec3::new(-18.0 * t, 0.0, 0.0);
            p.quad_front_leg_l.rotation_euler_deg = Vec3::new(0.0, 0.0, 62.0 * t);
            p.quad_front_leg_r.rotation_euler_deg = Vec3::new(0.0, 0.0, -62.0 * t);
            p.quad_back_leg_l.rotation_euler_deg = Vec3::new(0.0, 0.0, 62.0 * t);
            p.quad_back_leg_r.rotation_euler_deg = Vec3::new(0.0, 0.0, -62.0 * t);
        }
        AnimationKind::Special => {
            p.bone(BoneTag::Root).translation = Vec3::new(
                0.0,
                keyframe_f32(&[(0.0, -0.02), (0.5, 0.08), (1.0, 0.0)], t),
                0.0,
            );
            p.bone(BoneTag::Torso).rotation_euler_deg = Vec3::new(
                keyframe_f32(&[(0.0, 10.0), (0.5, -32.0), (1.0, 8.0)], t),
                0.0,
                0.0,
            );
            p.bone(BoneTag::Head).rotation_euler_deg = Vec3::new(
                keyframe_f32(&[(0.0, 6.0), (0.5, -26.0), (1.0, 6.0)], t),
                0.0,
                0.0,
            );
            let f_rot = keyframe_f32(&[(0.0, -10.0), (0.5, 42.0), (1.0, -15.0)], t);
            p.quad_front_leg_l.rotation_euler_deg = Vec3::new(f_rot, 0.0, 0.0);
            p.quad_front_leg_r.rotation_euler_deg = Vec3::new(f_rot, 0.0, 0.0);
        }
    }
}

fn eval_flying(anim: AnimationKind, t: f32, p: &mut PoseParams) {
    let s = (t * TAU).sin();
    let c = (t * TAU).cos();

    match anim {
        AnimationKind::Idle => {
            p.bone(BoneTag::Root).translation = Vec3::new(0.0, 0.22 + 0.05 * s, 0.0);
            p.bone(BoneTag::Torso).rotation_euler_deg = Vec3::new(5.0 * c, 0.0, 0.0);
            p.bone(BoneTag::WingL).rotation_euler_deg = Vec3::new(0.0, 0.0, 30.0 * s);
            p.bone(BoneTag::WingR).rotation_euler_deg = Vec3::new(0.0, 0.0, -30.0 * s);
            p.bone(BoneTag::Tail).rotation_euler_deg = Vec3::new(-8.0 * s, 0.0, 0.0);
        }
        AnimationKind::Walk => {
            p.bone(BoneTag::Root).translation = Vec3::new(0.0, 0.24 + 0.07 * s, 0.0);
            p.bone(BoneTag::Torso).rotation_euler_deg = Vec3::new(16.0 + 6.0 * c, 0.0, 0.0);
            p.bone(BoneTag::Head).rotation_euler_deg = Vec3::new(-10.0, 0.0, 0.0);
            p.bone(BoneTag::WingL).rotation_euler_deg = Vec3::new(0.0, 0.0, 46.0 * s);
            p.bone(BoneTag::WingR).rotation_euler_deg = Vec3::new(0.0, 0.0, -46.0 * s);
            p.bone(BoneTag::Tail).rotation_euler_deg = Vec3::new(-12.0 * s, 0.0, 0.0);
        }
        AnimationKind::Attack => {
            let dive = (t * PI).sin();
            p.bone(BoneTag::Root).translation = Vec3::new(0.0, 0.26 - 0.10 * dive, 0.08 * dive);
            p.bone(BoneTag::Torso).rotation_euler_deg = Vec3::new(-15.0 + 48.0 * t, 0.0, 0.0);
            p.bone(BoneTag::Head).rotation_euler_deg = Vec3::new(16.0 * dive, 0.0, 0.0);
            p.bone(BoneTag::WingL).rotation_euler_deg = Vec3::new(0.0, 0.0, -35.0 + 75.0 * t);
            p.bone(BoneTag::WingR).rotation_euler_deg = Vec3::new(0.0, 0.0, 35.0 - 75.0 * t);
        }
        AnimationKind::Hit => {
            p.bone(BoneTag::Root).translation = keyframe_vec3(
                &[
                    (0.0, Vec3::new(0.0, 0.28, -0.05)),
                    (1.0, Vec3::new(0.0, 0.18, -0.08)),
                ],
                t,
            );
            p.bone(BoneTag::Torso).rotation_euler_deg = keyframe_vec3(
                &[
                    (0.0, Vec3::new(-24.0, 0.0, 0.0)),
                    (1.0, Vec3::new(-8.0, 0.0, 16.0)),
                ],
                t,
            );
            p.bone(BoneTag::WingL).rotation_euler_deg =
                Vec3::new(0.0, 0.0, keyframe_f32(&[(0.0, 48.0), (1.0, -24.0)], t));
            p.bone(BoneTag::WingR).rotation_euler_deg =
                Vec3::new(0.0, 0.0, keyframe_f32(&[(0.0, -48.0), (1.0, 24.0)], t));
        }
        AnimationKind::Death => {
            p.bone(BoneTag::Root).translation = Vec3::new(0.0, 0.20 * (1.0 - t) - 0.15 * t, 0.0);
            p.bone(BoneTag::Torso).rotation_euler_deg = Vec3::new(15.0 + 68.0 * t, 0.0, 0.0);
            p.bone(BoneTag::WingL).rotation_euler_deg = Vec3::new(0.0, 0.0, -58.0 * t);
            p.bone(BoneTag::WingR).rotation_euler_deg = Vec3::new(0.0, 0.0, 58.0 * t);
        }
        AnimationKind::Special => {
            let arc = (t * PI).sin();
            p.bone(BoneTag::Root).translation = Vec3::new(0.0, 0.22 + 0.16 * arc, 0.0);
            p.bone(BoneTag::Torso).rotation_euler_deg = Vec3::new(-10.0 * arc, 36.0 * arc, 0.0);
            let flap = 52.0 * (t * 2.0 * PI).sin();
            p.bone(BoneTag::WingL).rotation_euler_deg = Vec3::new(0.0, 0.0, flap);
            p.bone(BoneTag::WingR).rotation_euler_deg = Vec3::new(0.0, 0.0, -flap);
        }
    }
}

fn volume_preserving_scale(sy: f32) -> Vec3 {
    let clamped_sy = sy.max(0.25);
    let sxz = 1.0 / clamped_sy.sqrt();
    Vec3::new(sxz, clamped_sy, sxz)
}

fn eval_blob(anim: AnimationKind, t: f32, p: &mut PoseParams) {
    let s = (t * TAU).sin();
    let c = (t * TAU).cos();

    match anim {
        AnimationKind::Idle => {
            let sy = 1.0 + 0.14 * s;
            p.bone(BoneTag::Root).scale = volume_preserving_scale(sy);
            p.bone(BoneTag::Head).rotation_euler_deg = Vec3::new(0.0, 0.0, 5.0 * s);
            p.bone(BoneTag::Horn).rotation_euler_deg = Vec3::new(6.0 * c, 0.0, 0.0);
        }
        AnimationKind::Walk => {
            let hop = (t * PI).sin().abs();
            let sy = 0.80 + 0.36 * hop;
            p.bone(BoneTag::Root).scale = volume_preserving_scale(sy);
            p.bone(BoneTag::Root).translation = Vec3::new(0.0, 0.14 * hop, 0.0);
            p.bone(BoneTag::Torso).rotation_euler_deg = Vec3::new(10.0 * c, 0.0, 0.0);
        }
        AnimationKind::Attack => {
            let sy = keyframe_f32(&[(0.0, 0.72), (0.35, 1.32), (0.67, 0.84), (1.0, 1.04)], t);
            p.bone(BoneTag::Root).scale = volume_preserving_scale(sy);
            p.bone(BoneTag::Root).translation = keyframe_vec3(
                &[
                    (0.0, Vec3::ZERO),
                    (0.35, Vec3::new(0.0, 0.10, 0.04)),
                    (0.67, Vec3::new(0.0, 0.02, 0.10)),
                    (1.0, Vec3::ZERO),
                ],
                t,
            );
            p.bone(BoneTag::Torso).rotation_euler_deg = Vec3::new(
                keyframe_f32(&[(0.0, -10.0), (0.67, 22.0), (1.0, 4.0)], t),
                0.0,
                0.0,
            );
        }
        AnimationKind::Hit => {
            let sy = keyframe_f32(&[(0.0, 0.68), (1.0, 1.18)], t);
            p.bone(BoneTag::Root).scale = volume_preserving_scale(sy);
            p.bone(BoneTag::Root).translation = Vec3::new(0.0, 0.0, -0.06);
            p.bone(BoneTag::Torso).rotation_euler_deg = keyframe_vec3(
                &[
                    (0.0, Vec3::new(-16.0, 0.0, 0.0)),
                    (1.0, Vec3::new(4.0, 0.0, 12.0)),
                ],
                t,
            );
        }
        AnimationKind::Death => {
            let sy = 1.0 - 0.66 * t;
            p.bone(BoneTag::Root).scale = volume_preserving_scale(sy);
            p.bone(BoneTag::Torso).rotation_euler_deg = Vec3::new(14.0 * t, 0.0, 0.0);
        }
        AnimationKind::Special => {
            let sy = keyframe_f32(&[(0.0, 0.70), (0.5, 1.35), (1.0, 0.84)], t);
            p.bone(BoneTag::Root).scale = volume_preserving_scale(sy);
            p.bone(BoneTag::Root).translation = Vec3::new(
                0.0,
                keyframe_f32(&[(0.0, 0.0), (0.5, 0.22), (1.0, 0.02)], t),
                0.0,
            );
            p.bone(BoneTag::Torso).rotation_euler_deg = Vec3::new(
                0.0,
                keyframe_f32(&[(0.0, 0.0), (0.5, 24.0), (1.0, 0.0)], t),
                0.0,
            );
        }
    }
}

pub fn evaluate_pose(rig: &MonsterRig, anim: AnimationKind, normalized_t: f32) -> EvaluatedPose {
    let t = normalized_t.clamp(0.0, 1.0);
    let mut params = PoseParams::default();

    match rig.archetype {
        Archetype::Biped => eval_biped(anim, t, &mut params),
        Archetype::Quadruped => eval_quadruped(anim, t, &mut params),
        Archetype::Flying => eval_flying(anim, t, &mut params),
        Archetype::Blob => eval_blob(anim, t, &mut params),
    }

    let mut world_matrices = [Mat4::IDENTITY; BONE_COUNT];
    for bone in &rig.bones {
        let idx = bone_index(bone.tag);
        let local = transform_around_pivot(bone.pivot, params.bones[idx]);
        let parent_world = match bone.parent {
            Some(parent_tag) => world_matrices[bone_index(parent_tag)],
            None => Mat4::IDENTITY,
        };
        world_matrices[idx] = parent_world * local;
    }

    let torso_world = world_matrices[bone_index(BoneTag::Torso)];
    let mut part_matrices = Vec::with_capacity(rig.part_bones.len());
    for (attach_idx, attachment) in rig.part_bones.iter().enumerate() {
        let mat = match (rig.archetype, attachment.bone) {
            (Archetype::Quadruped, BoneTag::LegL) => {
                let pivot = rig.leg_pivots[attach_idx]
                    .unwrap_or_else(|| rig.bones[bone_index(BoneTag::LegL)].pivot);
                let tf = if attachment.is_front_leg {
                    params.quad_front_leg_l
                } else {
                    params.quad_back_leg_l
                };
                torso_world * transform_around_pivot(pivot, tf)
            }
            (Archetype::Quadruped, BoneTag::LegR) => {
                let pivot = rig.leg_pivots[attach_idx]
                    .unwrap_or_else(|| rig.bones[bone_index(BoneTag::LegR)].pivot);
                let tf = if attachment.is_front_leg {
                    params.quad_front_leg_r
                } else {
                    params.quad_back_leg_r
                };
                torso_world * transform_around_pivot(pivot, tf)
            }
            (
                Archetype::Quadruped,
                BoneTag::Root
                | BoneTag::Torso
                | BoneTag::Head
                | BoneTag::ArmL
                | BoneTag::ArmR
                | BoneTag::WingL
                | BoneTag::WingR
                | BoneTag::Tail
                | BoneTag::Eye
                | BoneTag::Horn
                | BoneTag::Weapon,
            )
            | (Archetype::Biped | Archetype::Flying | Archetype::Blob, _) => {
                world_matrices[bone_index(attachment.bone)]
            }
        };
        part_matrices.push(mat);
    }

    EvaluatedPose { part_matrices }
}
