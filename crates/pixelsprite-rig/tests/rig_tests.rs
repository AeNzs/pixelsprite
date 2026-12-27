use std::collections::BTreeMap;

use glam::{Mat4, Vec3};
use pixelsprite_core::{
    default_animations, default_sidescroller_animations, AnimationKind, Archetype, BoneTag,
    MonsterSpec, PartSpec, ShapeKind, SCHEMA_VERSION,
};
use pixelsprite_mesh::build_monster_mesh;
use pixelsprite_rig::{build_rig, evaluate_pose, normalized_frame_t};

fn make_part(
    id: &str,
    shape: ShapeKind,
    bone: BoneTag,
    pos: [f32; 3],
    size: [f32; 3],
    mirror_x: bool,
) -> PartSpec {
    PartSpec {
        id: id.to_string(),
        shape,
        bone,
        pos,
        rot: [0.0, 0.0, 0.0],
        size,
        mat: "skin".to_string(),
        mirror_x,
        outline: Default::default(),
        pivot_override: None,
        emissive: false,
        taper: [1.0, 1.0],
        bend: 0.0,
    }
}

fn base_spec(id: &str, archetype: Archetype, parts: Vec<PartSpec>) -> MonsterSpec {
    let mut palette_groups = BTreeMap::new();
    palette_groups.insert("skin".to_string(), "#8a3b4f".to_string());
    MonsterSpec {
        schema_version: SCHEMA_VERSION,
        id: id.to_string(),
        archetype,
        seed: 0,
        palette_groups,
        material_finishes: BTreeMap::new(),
        effects: Vec::new(),
        parts,
    }
}

fn biped_with_arm_r_and_weapon() -> MonsterSpec {
    base_spec(
        "biped_armed",
        Archetype::Biped,
        vec![
            make_part(
                "body",
                ShapeKind::Ellipsoid,
                BoneTag::Torso,
                [0.0, 0.6, 0.0],
                [0.45, 0.5, 0.35],
                false,
            ),
            make_part(
                "arm_r",
                ShapeKind::Capsule,
                BoneTag::ArmR,
                [-0.32, 0.6, 0.0],
                [0.14, 0.38, 0.14],
                false,
            ),
            make_part(
                "club",
                ShapeKind::Cylinder,
                BoneTag::Weapon,
                [-0.34, 0.45, 0.2],
                [0.1, 0.4, 0.1],
                false,
            ),
        ],
    )
}

fn biped_without_arms_with_weapon() -> MonsterSpec {
    base_spec(
        "biped_no_arm",
        Archetype::Biped,
        vec![
            make_part(
                "body",
                ShapeKind::Ellipsoid,
                BoneTag::Torso,
                [0.0, 0.6, 0.0],
                [0.45, 0.5, 0.35],
                false,
            ),
            make_part(
                "club",
                ShapeKind::Cylinder,
                BoneTag::Weapon,
                [0.0, 0.6, 0.3],
                [0.1, 0.4, 0.1],
                false,
            ),
        ],
    )
}

fn minimal_spec_for_archetype(arch: Archetype) -> MonsterSpec {
    match arch {
        Archetype::Biped => base_spec(
            "test_biped",
            Archetype::Biped,
            vec![
                make_part(
                    "body",
                    ShapeKind::Ellipsoid,
                    BoneTag::Torso,
                    [0.0, 0.65, 0.0],
                    [0.46, 0.52, 0.34],
                    false,
                ),
                make_part(
                    "head",
                    ShapeKind::Sphere,
                    BoneTag::Head,
                    [0.0, 1.1, 0.0],
                    [0.36, 0.34, 0.34],
                    false,
                ),
                make_part(
                    "arm",
                    ShapeKind::Capsule,
                    BoneTag::ArmL,
                    [0.32, 0.68, 0.0],
                    [0.14, 0.36, 0.14],
                    true,
                ),
                make_part(
                    "leg",
                    ShapeKind::Capsule,
                    BoneTag::LegL,
                    [0.14, 0.22, 0.0],
                    [0.15, 0.44, 0.16],
                    true,
                ),
                make_part(
                    "tail",
                    ShapeKind::Cone,
                    BoneTag::Tail,
                    [0.0, 0.48, -0.32],
                    [0.12, 0.12, 0.38],
                    false,
                ),
            ],
        ),
        Archetype::Quadruped => base_spec(
            "test_quad",
            Archetype::Quadruped,
            vec![
                make_part(
                    "body",
                    ShapeKind::Ellipsoid,
                    BoneTag::Torso,
                    [0.0, 0.52, 0.0],
                    [0.42, 0.36, 0.72],
                    false,
                ),
                make_part(
                    "head",
                    ShapeKind::Box,
                    BoneTag::Head,
                    [0.0, 0.75, 0.46],
                    [0.30, 0.28, 0.32],
                    false,
                ),
                make_part(
                    "leg_f",
                    ShapeKind::Capsule,
                    BoneTag::LegL,
                    [0.18, 0.22, 0.28],
                    [0.12, 0.44, 0.12],
                    true,
                ),
                make_part(
                    "leg_b",
                    ShapeKind::Capsule,
                    BoneTag::LegL,
                    [0.18, 0.22, -0.28],
                    [0.12, 0.44, 0.12],
                    true,
                ),
                make_part(
                    "tail",
                    ShapeKind::Cone,
                    BoneTag::Tail,
                    [0.0, 0.56, -0.52],
                    [0.10, 0.10, 0.36],
                    false,
                ),
            ],
        ),
        Archetype::Flying => base_spec(
            "test_fly",
            Archetype::Flying,
            vec![
                make_part(
                    "body",
                    ShapeKind::Ellipsoid,
                    BoneTag::Torso,
                    [0.0, 0.45, 0.0],
                    [0.32, 0.38, 0.28],
                    false,
                ),
                make_part(
                    "head",
                    ShapeKind::Sphere,
                    BoneTag::Head,
                    [0.0, 0.74, 0.04],
                    [0.26, 0.24, 0.24],
                    false,
                ),
                make_part(
                    "wing",
                    ShapeKind::Prism,
                    BoneTag::WingL,
                    [0.46, 0.55, 0.0],
                    [0.68, 0.36, 0.08],
                    true,
                ),
                make_part(
                    "tail",
                    ShapeKind::Cone,
                    BoneTag::Tail,
                    [0.0, 0.32, -0.26],
                    [0.08, 0.08, 0.28],
                    false,
                ),
            ],
        ),
        Archetype::Blob => base_spec(
            "test_blob",
            Archetype::Blob,
            vec![
                make_part(
                    "body",
                    ShapeKind::Sphere,
                    BoneTag::Torso,
                    [0.0, 0.35, 0.0],
                    [0.70, 0.70, 0.70],
                    false,
                ),
                make_part(
                    "eye",
                    ShapeKind::Sphere,
                    BoneTag::Eye,
                    [0.14, 0.46, 0.28],
                    [0.10, 0.12, 0.08],
                    true,
                ),
                make_part(
                    "horn",
                    ShapeKind::Cone,
                    BoneTag::Horn,
                    [0.12, 0.74, 0.0],
                    [0.10, 0.18, 0.10],
                    true,
                ),
            ],
        ),
    }
}

#[test]
fn normalized_frame_t_never_duplicates_loop_endpoints() {
    assert!((normalized_frame_t(0, 4, true) - 0.0).abs() < 1e-6);
    assert!((normalized_frame_t(1, 4, true) - 0.25).abs() < 1e-6);
    assert!((normalized_frame_t(3, 4, true) - 0.75).abs() < 1e-6);
    assert!((normalized_frame_t(0, 4, false) - 0.0).abs() < 1e-6);
    assert!((normalized_frame_t(3, 4, false) - 1.0).abs() < 1e-6);
    assert!((normalized_frame_t(0, 1, false) - 0.0).abs() < 1e-6);
    assert!((normalized_frame_t(0, 1, true) - 0.0).abs() < 1e-6);
}

#[test]
fn weapon_attaches_to_arm_r_when_present_or_falls_back_to_torso() {
    let spec_with_arm = biped_with_arm_r_and_weapon();
    let mesh = build_monster_mesh(&spec_with_arm).expect("mesh");
    let rig = build_rig(Archetype::Biped, &mesh);
    let weapon_bone = rig
        .bones
        .iter()
        .find(|b| b.tag == BoneTag::Weapon)
        .expect("weapon bone");
    assert_eq!(weapon_bone.parent, Some(BoneTag::ArmR));

    let spec_no_arm = biped_without_arms_with_weapon();
    let mesh2 = build_monster_mesh(&spec_no_arm).expect("mesh");
    let rig2 = build_rig(Archetype::Biped, &mesh2);
    let weapon_bone2 = rig2
        .bones
        .iter()
        .find(|b| b.tag == BoneTag::Weapon)
        .expect("weapon bone");
    assert_eq!(weapon_bone2.parent, Some(BoneTag::Torso));
}

#[test]
fn rig_contains_all_13_bones_in_topological_order_and_respects_pivot_override() {
    let mut spec = minimal_spec_for_archetype(Archetype::Biped);
    spec.parts[0].pivot_override = Some([0.1, 0.2, 0.3]);
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(Archetype::Biped, &mesh);
    assert_eq!(rig.bones.len(), 13);
    assert_eq!(rig.bones[0].tag, BoneTag::Root);
    assert_eq!(rig.bones[0].parent, None);

    for (idx, bone) in rig.bones.iter().enumerate() {
        if let Some(parent) = bone.parent {
            let p_idx = rig
                .bones
                .iter()
                .position(|b| b.tag == parent)
                .expect("parent exists");
            assert!(p_idx < idx, "parent {parent:?} must precede {:?}", bone.tag);
        }
    }

    let torso = rig
        .bones
        .iter()
        .find(|b| b.tag == BoneTag::Torso)
        .expect("torso");
    assert!((torso.pivot - Vec3::new(0.1, 0.2, 0.3)).length() < 1e-6);
}

#[test]
fn quadruped_detects_front_and_back_legs_and_uses_diagonal_gait() {
    let spec = minimal_spec_for_archetype(Archetype::Quadruped);
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(Archetype::Quadruped, &mesh);

    let leg_attachments: Vec<_> = rig
        .part_bones
        .iter()
        .filter(|pb| matches!(pb.bone, BoneTag::LegL | BoneTag::LegR))
        .collect();
    assert_eq!(leg_attachments.len(), 4);
    assert_eq!(leg_attachments.iter().filter(|l| l.is_front_leg).count(), 2);
    assert_eq!(
        leg_attachments.iter().filter(|l| !l.is_front_leg).count(),
        2
    );

    let pose = evaluate_pose(&rig, AnimationKind::Walk, 0.25);
    let fl = leg_attachments
        .iter()
        .find(|l| l.bone == BoneTag::LegL && l.is_front_leg)
        .expect("fl");
    let bl = leg_attachments
        .iter()
        .find(|l| l.bone == BoneTag::LegL && !l.is_front_leg)
        .expect("bl");
    let br = leg_attachments
        .iter()
        .find(|l| l.bone == BoneTag::LegR && !l.is_front_leg)
        .expect("br");
    assert!(
        !(pose.part_matrices[fl.part_index] - pose.part_matrices[bl.part_index])
            .abs_diff_eq(Mat4::ZERO, 1e-3),
        "front-left and back-left legs should phase differently in quadruped walk"
    );
    // Diagonal gait: front_l and back_r rotate in same direction while back_l opposes
    let fl_z = pose.part_matrices[fl.part_index]
        .transform_vector3(Vec3::Y)
        .z;
    let br_z = pose.part_matrices[br.part_index]
        .transform_vector3(Vec3::Y)
        .z;
    let bl_z = pose.part_matrices[bl.part_index]
        .transform_vector3(Vec3::Y)
        .z;
    assert!(fl_z * br_z > 0.0, "front_l and back_r should move in phase");
    assert!(fl_z * bl_z < 0.0, "front_l and back_l should oppose");
}

#[test]
fn pose_evaluation_is_stateless_and_all_archetypes_animate_across_all_6_animations() {
    let all_anims = [
        AnimationKind::Idle,
        AnimationKind::Walk,
        AnimationKind::Attack,
        AnimationKind::Hit,
        AnimationKind::Death,
        AnimationKind::Special,
    ];
    for arch in [
        Archetype::Biped,
        Archetype::Quadruped,
        Archetype::Flying,
        Archetype::Blob,
    ] {
        let spec = minimal_spec_for_archetype(arch);
        let mesh = build_monster_mesh(&spec).expect("mesh");
        let rig = build_rig(arch, &mesh);

        let p_direct = evaluate_pose(&rig, AnimationKind::Walk, 0.5);
        let _ = evaluate_pose(&rig, AnimationKind::Death, 1.0);
        let p_after = evaluate_pose(&rig, AnimationKind::Walk, 0.5);
        assert_eq!(p_direct.part_matrices.len(), mesh.parts.len());
        for (a, b) in p_direct
            .part_matrices
            .iter()
            .zip(p_after.part_matrices.iter())
        {
            assert!((*a - *b).abs_diff_eq(Mat4::ZERO, 1e-6));
        }

        for anim in all_anims {
            let p0 = evaluate_pose(&rig, anim, 0.0);
            let p1 = evaluate_pose(&rig, anim, 0.25);
            let p2 = evaluate_pose(&rig, anim, 1.0);
            let differs_01 = p0
                .part_matrices
                .iter()
                .zip(p1.part_matrices.iter())
                .any(|(a, b)| !(*a - *b).abs_diff_eq(Mat4::ZERO, 1e-4));
            let differs_02 = p0
                .part_matrices
                .iter()
                .zip(p2.part_matrices.iter())
                .any(|(a, b)| !(*a - *b).abs_diff_eq(Mat4::ZERO, 1e-4));
            assert!(
                differs_01 || differs_02,
                "{arch:?} {anim:?} produced static pose across keyframes"
            );
        }

        // Walk must remain in-place (root/torso center does not drift over cycles)
        let w0 = evaluate_pose(&rig, AnimationKind::Walk, 0.0);
        let w1 = evaluate_pose(&rig, AnimationKind::Walk, 1.0);
        assert!(
            (w0.part_matrices[0] - w1.part_matrices[0]).abs_diff_eq(Mat4::ZERO, 1e-4),
            "{arch:?} Walk must loop in place without cumulative drift"
        );
    }
}

#[test]
fn blob_uses_volume_preserving_squash_stretch_and_flying_hovers_above_ground() {
    let blob_spec = minimal_spec_for_archetype(Archetype::Blob);
    let blob_mesh = build_monster_mesh(&blob_spec).expect("mesh");
    let blob_rig = build_rig(Archetype::Blob, &blob_mesh);
    for t in [0.0_f32, 0.25, 0.5, 0.75] {
        let pose = evaluate_pose(&blob_rig, AnimationKind::Idle, t);
        let m = pose.part_matrices[0];
        let sx = m.x_axis.truncate().length();
        let sy = m.y_axis.truncate().length();
        let sz = m.z_axis.truncate().length();
        assert!((sx - sz).abs() < 1e-4, "blob sx={sx} != sz={sz}");
        assert!(
            (sx * sy * sz - 1.0).abs() < 1e-3,
            "blob volume not preserved: {}",
            sx * sy * sz
        );
    }

    let fly_spec = minimal_spec_for_archetype(Archetype::Flying);
    let fly_mesh = build_monster_mesh(&fly_spec).expect("mesh");
    let fly_rig = build_rig(Archetype::Flying, &fly_mesh);
    let wing_part = fly_mesh
        .parts
        .iter()
        .find(|p| p.bone == BoneTag::WingL)
        .expect("wing_l part");
    let (w_min, w_max) = pixelsprite_mesh::aabb_of(&wing_part.vertices);
    let w_mid_y = (w_min.y + w_max.y) * 0.5;
    let wing_bone = fly_rig
        .bones
        .iter()
        .find(|b| b.tag == BoneTag::WingL)
        .expect("wing_l bone");
    assert!(
        (wing_bone.pivot.y - w_mid_y).abs() < 1e-4,
        "wing pivot.y {} must match center height {w_mid_y}",
        wing_bone.pivot.y
    );

    for anim in [AnimationKind::Idle, AnimationKind::Walk] {
        for t in [0.0_f32, 0.25, 0.5, 0.75] {
            let pose = evaluate_pose(&fly_rig, anim, t);
            let body_center = Vec3::new(0.0, 0.45, 0.0);
            let transformed = pose.part_matrices[0].transform_point3(body_center);
            assert!(
                transformed.y > body_center.y + 0.05,
                "flying {anim:?} at t={t} did not hover positively above Y=0: {} <= {}",
                transformed.y,
                body_center.y
            );
        }
    }
}

#[test]
fn quadruped_multi_part_limbs_share_pivot_keep_paws_attached_and_honor_override() {
    let mut front_leg = make_part(
        "front_leg",
        ShapeKind::Capsule,
        BoneTag::LegL,
        [0.14, 0.22, 0.20],
        [0.12, 0.38, 0.12],
        true,
    );
    front_leg.pivot_override = Some([0.14, 0.40, 0.22]);

    let spec = base_spec(
        "quad_with_paws",
        Archetype::Quadruped,
        vec![
            make_part(
                "torso",
                ShapeKind::Ellipsoid,
                BoneTag::Torso,
                [0.0, 0.48, 0.0],
                [0.38, 0.36, 0.68],
                false,
            ),
            front_leg,
            make_part(
                "front_paw",
                ShapeKind::RoundedBox,
                BoneTag::LegL,
                [0.14, 0.06, 0.24],
                [0.12, 0.08, 0.15],
                true,
            ),
            make_part(
                "back_leg",
                ShapeKind::Capsule,
                BoneTag::LegL,
                [0.14, 0.22, -0.20],
                [0.13, 0.38, 0.13],
                true,
            ),
            make_part(
                "back_paw",
                ShapeKind::RoundedBox,
                BoneTag::LegL,
                [0.14, 0.06, -0.17],
                [0.12, 0.08, 0.15],
                true,
            ),
        ],
    );

    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(Archetype::Quadruped, &mesh);

    let idx_of = |name: &str| {
        mesh.parts
            .iter()
            .position(|p| p.name == name)
            .unwrap_or_else(|| panic!("missing part {name}"))
    };
    let pairs = [
        ("front_leg", "front_paw"),
        ("front_leg_mirror", "front_paw_mirror"),
        ("back_leg", "back_paw"),
        ("back_leg_mirror", "back_paw_mirror"),
    ];

    for anim in [
        AnimationKind::Walk,
        AnimationKind::Attack,
        AnimationKind::Death,
        AnimationKind::Special,
    ] {
        for t in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
            let pose = evaluate_pose(&rig, anim, t);
            for (leg_name, paw_name) in pairs {
                let leg_m = pose.part_matrices[idx_of(leg_name)];
                let paw_m = pose.part_matrices[idx_of(paw_name)];
                assert!(
                    (leg_m - paw_m).abs_diff_eq(Mat4::ZERO, 1e-5),
                    "{anim:?} t={t}: {leg_name} and {paw_name} diverged: {leg_m:?} vs {paw_m:?}"
                );
            }
        }
    }

    // Verify front-left override pivot stays fixed under pure leg rotation in Walk (t=0.25, bounce=0)
    // and mirrors X onto front-right limb.
    let pose_stride = evaluate_pose(&rig, AnimationKind::Walk, 0.25);
    let fl_pivot = Vec3::new(0.14, 0.40, 0.22);
    let fr_pivot = Vec3::new(-0.14, 0.40, 0.22);
    let torso_m = pose_stride.part_matrices[idx_of("torso")];
    let fl_paw_m = pose_stride.part_matrices[idx_of("front_paw")];
    let fr_paw_m = pose_stride.part_matrices[idx_of("front_paw_mirror")];
    assert!(
        (fl_paw_m.transform_point3(fl_pivot) - torso_m.transform_point3(fl_pivot)).length() < 1e-5,
        "front_paw did not rotate around front_leg pivot_override"
    );
    assert!(
        (fr_paw_m.transform_point3(fr_pivot) - torso_m.transform_point3(fr_pivot)).length() < 1e-5,
        "front_paw_mirror did not rotate around mirrored pivot_override"
    );
}

#[test]
fn default_walk_bounce_and_flying_special_wings_sample_nonzero_motion() {
    let anims = default_animations();
    let walk_preset = anims
        .iter()
        .find(|a| a.kind == AnimationKind::Walk)
        .expect("walk preset");
    let special_preset = anims
        .iter()
        .find(|a| a.kind == AnimationKind::Special)
        .expect("special preset");

    for (arch, min_bounce) in [(Archetype::Biped, 0.035_f32), (Archetype::Quadruped, 0.025)] {
        let spec = minimal_spec_for_archetype(arch);
        let mesh = build_monster_mesh(&spec).expect("mesh");
        let rig = build_rig(arch, &mesh);

        let mut ys = Vec::new();
        for f in 0..walk_preset.frame_count {
            let t = normalized_frame_t(f, walk_preset.frame_count, walk_preset.loop_anim);
            let pose = evaluate_pose(&rig, AnimationKind::Walk, t);
            ys.push(pose.part_matrices[0].transform_point3(Vec3::ZERO).y);
        }
        let min_y = ys.iter().copied().fold(f32::INFINITY, f32::min);
        let max_y = ys.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        assert!(
            max_y - min_y >= min_bounce,
            "{arch:?} default Walk bounce too small: {ys:?}"
        );
    }

    let fly_spec = minimal_spec_for_archetype(Archetype::Flying);
    let fly_mesh = build_monster_mesh(&fly_spec).expect("mesh");
    let fly_rig = build_rig(Archetype::Flying, &fly_mesh);
    let wing_idx = fly_mesh
        .parts
        .iter()
        .position(|p| p.bone == BoneTag::WingL)
        .expect("wing_l");
    let wing_tip = Vec3::new(0.80, 0.55, 0.0);

    let mut tip_ys = Vec::new();
    for f in 0..special_preset.frame_count {
        let t = normalized_frame_t(f, special_preset.frame_count, special_preset.loop_anim);
        let pose = evaluate_pose(&fly_rig, AnimationKind::Special, t);
        let torso_inv = pose.part_matrices[0].inverse();
        let local_tip = (torso_inv * pose.part_matrices[wing_idx]).transform_point3(wing_tip);
        tip_ys.push(local_tip.y);
    }
    let min_tip = tip_ys.iter().copied().fold(f32::INFINITY, f32::min);
    let max_tip = tip_ys.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    assert!(
        max_tip - min_tip > 0.35,
        "flying default Special wing sweep too small: {tip_ys:?}"
    );
    assert!(
        (tip_ys[0] - tip_ys[2]).abs() > 0.05,
        "flying default Special windup and recovery frames should be distinct: {tip_ys:?}"
    );
}

#[test]
fn arm_shoulder_stays_inner_with_shield_and_weapon_pivots_near_hand() {
    let spec = base_spec(
        "guard_pivot",
        Archetype::Biped,
        vec![
            make_part(
                "torso",
                ShapeKind::Box,
                BoneTag::Torso,
                [0.0, 0.55, 0.0],
                [0.42, 0.46, 0.30],
                false,
            ),
            make_part(
                "arm_l",
                ShapeKind::Capsule,
                BoneTag::ArmL,
                [0.26, 0.58, 0.0],
                [0.12, 0.32, 0.12],
                true,
            ),
            make_part(
                "shield",
                ShapeKind::Box,
                BoneTag::ArmL,
                [0.48, 0.52, 0.10],
                [0.22, 0.34, 0.08],
                false,
            ),
            make_part(
                "spear",
                ShapeKind::Cylinder,
                BoneTag::Weapon,
                [-0.26, 0.72, 0.04],
                [0.06, 0.90, 0.06],
                false,
            ),
        ],
    );
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(Archetype::Biped, &mesh);

    let arm_l = rig
        .bones
        .iter()
        .find(|b| b.tag == BoneTag::ArmL)
        .expect("arm_l");
    // Must stay at inner edge of arm_l (0.20), not pulled outward to shield center (~0.40)
    assert!(
        arm_l.pivot.x < 0.25,
        "shoulder pivot pulled outward by shield: {}",
        arm_l.pivot.x
    );

    let weapon = rig
        .bones
        .iter()
        .find(|b| b.tag == BoneTag::Weapon)
        .expect("weapon");
    // Spear spans y in [0.27, 1.17] (center 0.72); grip near ArmR hand must be well below center
    assert!(
        weapon.pivot.y < 0.55,
        "weapon pivot should sit near hand grip, got {}",
        weapon.pivot.y
    );
}

#[test]
fn sidescroller_animations_produce_finite_distinct_poses_for_all_archetypes() {
    let sc_anims = [
        AnimationKind::Jump,
        AnimationKind::Fall,
        AnimationKind::DodgeRoll,
        AnimationKind::GroundSlam,
        AnimationKind::LedgeGrab,
    ];
    for archetype in [
        Archetype::Biped,
        Archetype::Quadruped,
        Archetype::Flying,
        Archetype::Blob,
    ] {
        let spec = minimal_spec_for_archetype(archetype);
        let mesh = build_monster_mesh(&spec).expect("mesh");
        let rig = build_rig(archetype, &mesh);
        for anim in sc_anims {
            let p0 = evaluate_pose(&rig, anim, 0.0);
            let p1 = evaluate_pose(&rig, anim, 0.5);
            let p2 = evaluate_pose(&rig, anim, 1.0);
            for pose in [&p0, &p1, &p2] {
                assert!(!pose.part_matrices.is_empty());
                for m in &pose.part_matrices {
                    assert!(m.to_cols_array().iter().all(|v| v.is_finite()));
                }
            }
            assert!(
                p0.part_matrices != p1.part_matrices || p1.part_matrices != p2.part_matrices,
                "static pose for {archetype:?}::{anim:?}"
            );
        }

        // Verify sampled frames from default_sidescroller_animations() produce distinct adjacent poses
        for preset in default_sidescroller_animations()
            .into_iter()
            .filter(|p| sc_anims.contains(&p.kind))
        {
            let frames: Vec<_> = (0..preset.frame_count)
                .map(|f| {
                    let t = normalized_frame_t(f, preset.frame_count, preset.loop_anim);
                    evaluate_pose(&rig, preset.kind, t)
                })
                .collect();
            for pair in frames.windows(2) {
                assert!(
                    pair[0]
                        .part_matrices
                        .iter()
                        .zip(pair[1].part_matrices.iter())
                        .any(|(a, b)| !(*a - *b).abs_diff_eq(Mat4::ZERO, 1e-4)),
                    "{archetype:?}::{:?} has identical adjacent preset frames",
                    preset.kind
                );
            }
        }
    }
}
