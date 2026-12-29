use std::collections::BTreeMap;

use glam::Vec3;
use pixelsprite_core::{
    AnimationKind, AnimationPreset, Archetype, BoneTag, DirectionSpec, MonsterSpec, OutlineMode,
    PartSpec, RenderPreset, ShapeKind, SCHEMA_VERSION,
};
use pixelsprite_mesh::build_monster_mesh;
use pixelsprite_render::{camera_basis, compute_global_framing, render_all_frames};
use pixelsprite_rig::build_rig;

fn make_part(
    id: &str,
    shape: ShapeKind,
    bone: BoneTag,
    pos: [f32; 3],
    size: [f32; 3],
    mat: &str,
    mirror_x: bool,
) -> PartSpec {
    PartSpec {
        id: id.to_string(),
        shape,
        bone,
        pos,
        rot: [0.0, 0.0, 0.0],
        size,
        mat: mat.to_string(),
        mirror_x,
        outline: OutlineMode::Full,
        pivot_override: None,
        emissive: false,
        taper: [1.0, 1.0],
        bend: 0.0,
    }
}

fn sample_biped_spec() -> MonsterSpec {
    let mut palette_groups = BTreeMap::new();
    palette_groups.insert("skin".to_string(), "#8a3b4f".to_string());
    palette_groups.insert("horn".to_string(), "#d9c6a5".to_string());
    palette_groups.insert("eye".to_string(), "#ffe066".to_string());

    let mut eye = make_part(
        "eye",
        ShapeKind::Sphere,
        BoneTag::Eye,
        [0.11, 1.02, 0.18],
        [0.09, 0.10, 0.06],
        "eye",
        true,
    );
    eye.outline = OutlineMode::None;

    MonsterSpec {
        schema_version: SCHEMA_VERSION,
        id: "imp_test".to_string(),
        archetype: Archetype::Biped,
        seed: 0,
        palette_groups,
        material_finishes: BTreeMap::new(),
        effects: Vec::new(),
        parts: vec![
            make_part(
                "body",
                ShapeKind::Ellipsoid,
                BoneTag::Torso,
                [0.0, 0.62, 0.0],
                [0.48, 0.52, 0.36],
                "skin",
                false,
            ),
            make_part(
                "head",
                ShapeKind::Sphere,
                BoneTag::Head,
                [0.0, 1.02, 0.0],
                [0.38, 0.34, 0.34],
                "skin",
                false,
            ),
            eye,
            make_part(
                "horn",
                ShapeKind::Cone,
                BoneTag::Horn,
                [0.13, 1.24, 0.0],
                [0.10, 0.20, 0.10],
                "horn",
                true,
            ),
            make_part(
                "arm",
                ShapeKind::Capsule,
                BoneTag::ArmL,
                [0.32, 0.64, 0.0],
                [0.14, 0.36, 0.14],
                "skin",
                true,
            ),
            make_part(
                "leg",
                ShapeKind::Capsule,
                BoneTag::LegL,
                [0.13, 0.20, 0.0],
                [0.15, 0.40, 0.16],
                "skin",
                true,
            ),
            make_part(
                "tail",
                ShapeKind::Cone,
                BoneTag::Tail,
                [0.0, 0.48, -0.28],
                [0.10, 0.10, 0.34],
                "skin",
                false,
            ),
        ],
    }
}

fn biped_with_extreme_long_weapon() -> MonsterSpec {
    let mut spec = sample_biped_spec();
    spec.parts.push(make_part(
        "giant_lance",
        ShapeKind::Box,
        BoneTag::Weapon,
        [-2.0, 0.65, 2.2],
        [4.2, 0.14, 0.14],
        "horn",
        false,
    ));
    spec
}

fn sample_spec_for_archetype(arch: Archetype) -> MonsterSpec {
    let mut palette_groups = BTreeMap::new();
    palette_groups.insert("skin".to_string(), "#5577aa".to_string());
    match arch {
        Archetype::Biped => sample_biped_spec(),
        Archetype::Quadruped => MonsterSpec {
            schema_version: SCHEMA_VERSION,
            id: "wolf_test".to_string(),
            archetype: Archetype::Quadruped,
            seed: 0,
            palette_groups,
            material_finishes: BTreeMap::new(),
            effects: Vec::new(),
            parts: vec![
                make_part(
                    "body",
                    ShapeKind::Ellipsoid,
                    BoneTag::Torso,
                    [0.0, 0.52, 0.0],
                    [0.42, 0.36, 0.72],
                    "skin",
                    false,
                ),
                make_part(
                    "head",
                    ShapeKind::Box,
                    BoneTag::Head,
                    [0.0, 0.74, 0.44],
                    [0.30, 0.28, 0.32],
                    "skin",
                    false,
                ),
                make_part(
                    "leg_f",
                    ShapeKind::Capsule,
                    BoneTag::LegL,
                    [0.16, 0.22, 0.26],
                    [0.12, 0.44, 0.12],
                    "skin",
                    true,
                ),
                make_part(
                    "leg_b",
                    ShapeKind::Capsule,
                    BoneTag::LegL,
                    [0.16, 0.22, -0.26],
                    [0.12, 0.44, 0.12],
                    "skin",
                    true,
                ),
                make_part(
                    "tail",
                    ShapeKind::Cone,
                    BoneTag::Tail,
                    [0.0, 0.56, -0.48],
                    [0.10, 0.10, 0.36],
                    "skin",
                    false,
                ),
            ],
        },
        Archetype::Flying => MonsterSpec {
            schema_version: SCHEMA_VERSION,
            id: "bat_test".to_string(),
            archetype: Archetype::Flying,
            seed: 0,
            palette_groups,
            material_finishes: BTreeMap::new(),
            effects: Vec::new(),
            parts: vec![
                make_part(
                    "body",
                    ShapeKind::Ellipsoid,
                    BoneTag::Torso,
                    [0.0, 0.45, 0.0],
                    [0.34, 0.40, 0.28],
                    "skin",
                    false,
                ),
                make_part(
                    "head",
                    ShapeKind::Sphere,
                    BoneTag::Head,
                    [0.0, 0.74, 0.04],
                    [0.28, 0.26, 0.24],
                    "skin",
                    false,
                ),
                make_part(
                    "wing",
                    ShapeKind::Prism,
                    BoneTag::WingL,
                    [0.46, 0.56, 0.0],
                    [0.68, 0.36, 0.08],
                    "skin",
                    true,
                ),
            ],
        },
        Archetype::Blob => MonsterSpec {
            schema_version: SCHEMA_VERSION,
            id: "slime_test".to_string(),
            archetype: Archetype::Blob,
            seed: 0,
            palette_groups,
            material_finishes: BTreeMap::new(),
            effects: Vec::new(),
            parts: vec![
                make_part(
                    "body",
                    ShapeKind::Sphere,
                    BoneTag::Torso,
                    [0.0, 0.35, 0.0],
                    [0.70, 0.70, 0.70],
                    "skin",
                    false,
                ),
                make_part(
                    "horn",
                    ShapeKind::Cone,
                    BoneTag::Horn,
                    [0.12, 0.74, 0.0],
                    [0.12, 0.20, 0.12],
                    "skin",
                    true,
                ),
            ],
        },
    }
}

#[test]
fn camera_orbit_is_ccw_from_above() {
    let front = camera_basis(0.0, 0.0);
    let side = camera_basis(90.0, 0.0);
    let p_front = front.view_matrix.transform_point3(Vec3::X);
    assert!(
        p_front.x > 0.9,
        "expected +X -> +view_x at 0 deg, got {p_front:?}"
    );
    let p_side = side.view_matrix.transform_point3(Vec3::X);
    assert!(
        p_side.z > 0.9,
        "expected +X -> +view_z at 90 deg, got {p_side:?}"
    );
}

#[test]
fn global_framing_prevents_clipping_and_leaves_1px_outline_margin() {
    let spec = sample_biped_spec();
    let preset = RenderPreset::default();
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(spec.archetype, &mesh);
    let (framing, frames) = render_all_frames(&mesh, &rig, &preset);
    assert_eq!(frames.len(), 105);
    assert_eq!(framing.pivot_px[0], (preset.sprite_size / 2) as i32);
    assert!(framing.pivot_px[1] <= (preset.sprite_size - preset.margin_bottom_px) as i32);

    for f in &frames {
        let g = &f.gbuffer;
        let mut opaque_count = 0usize;
        for y in 0..g.height {
            for x in 0..g.width {
                let a = g.alpha[(y * g.width + x) as usize];
                if a > 0 {
                    opaque_count += 1;
                    assert!(
                        x >= 1 && x < g.width - 1 && y >= 1 && y < g.height - 1,
                        "pixel touched border in {:?} {} frame {} at ({x},{y})",
                        f.animation,
                        f.direction.name,
                        f.frame_index
                    );
                }
            }
        }
        assert!(
            opaque_count > 0,
            "empty frame {:?} {}",
            f.animation,
            f.direction.name
        );
    }
}

#[test]
fn upright_zero_elevation_keeps_exact_base_pivot_y() {
    let mut palette_groups = BTreeMap::new();
    palette_groups.insert("skin".to_string(), "#8a3b4f".to_string());
    let spec = MonsterSpec {
        schema_version: SCHEMA_VERSION,
        id: "upright_box".to_string(),
        archetype: Archetype::Biped,
        seed: 0,
        palette_groups,
        material_finishes: BTreeMap::new(),
        effects: Vec::new(),
        parts: vec![make_part(
            "pillar",
            ShapeKind::Box,
            BoneTag::Torso,
            [0.0, 0.5, 0.0],
            [0.4, 1.0, 0.4],
            "skin",
            false,
        )],
    };
    let preset = RenderPreset {
        camera_elevation_deg: 0.0,
        directions: vec![DirectionSpec {
            name: "front".to_string(),
            yaw_deg: 0.0,
        }],
        animations: vec![AnimationPreset {
            kind: AnimationKind::Idle,
            frame_count: 1,
            frame_duration_ms: 200,
            loop_anim: true,
        }],
        ..RenderPreset::default()
    };
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(spec.archetype, &mesh);
    let framing = compute_global_framing(&mesh, &rig, &preset);
    assert_eq!(
        framing.pivot_px[1],
        (preset.sprite_size - preset.margin_bottom_px) as i32
    );
}

#[test]
fn emits_framing_warning_when_wide_pose_shrinks_idle_below_45_percent() {
    let spec = biped_with_extreme_long_weapon();
    let preset = RenderPreset::default();
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(spec.archetype, &mesh);
    let framing = compute_global_framing(&mesh, &rig, &preset);
    assert!(
        framing.idle_height_ratio < 0.45,
        "expected idle_height_ratio < 0.45, got {}",
        framing.idle_height_ratio
    );
    assert!(framing.framing_warning.is_some());
}

#[test]
fn supersample_2x_rasterizes_clean_gbuffer_at_target_dimensions() {
    let spec = sample_biped_spec();
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(spec.archetype, &mesh);
    let preset = RenderPreset {
        supersample: 2,
        directions: vec![DirectionSpec {
            name: "front".to_string(),
            yaw_deg: 0.0,
        }],
        animations: vec![AnimationPreset {
            kind: AnimationKind::Idle,
            frame_count: 1,
            frame_duration_ms: 200,
            loop_anim: true,
        }],
        ..RenderPreset::default()
    };
    let (_framing, frames) = render_all_frames(&mesh, &rig, &preset);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].gbuffer.width, 64);
    assert_eq!(frames[0].gbuffer.height, 64);
    assert!(frames[0].gbuffer.alpha.contains(&255));
}

#[test]
fn renders_all_four_archetypes_across_105_frames_without_clipping() {
    let preset = RenderPreset::default();
    for arch in [
        Archetype::Biped,
        Archetype::Quadruped,
        Archetype::Flying,
        Archetype::Blob,
    ] {
        let spec = sample_spec_for_archetype(arch);
        let mesh = build_monster_mesh(&spec).expect("mesh");
        let rig = build_rig(arch, &mesh);
        let (_framing, frames) = render_all_frames(&mesh, &rig, &preset);
        assert_eq!(frames.len(), 105);
        for f in &frames {
            let g = &f.gbuffer;
            let mut opaque_count = 0usize;
            for y in 0..g.height {
                for x in 0..g.width {
                    if g.alpha[(y * g.width + x) as usize] > 0 {
                        opaque_count += 1;
                        assert!(
                            x >= 1 && x < g.width - 1 && y >= 1 && y < g.height - 1,
                            "{arch:?} pixel touched border in {:?} {} frame {} at ({x},{y})",
                            f.animation,
                            f.direction.name,
                            f.frame_index
                        );
                    }
                }
            }
            assert!(
                opaque_count > 0,
                "{arch:?} empty frame {:?} {}",
                f.animation,
                f.direction.name
            );
        }
    }
}
