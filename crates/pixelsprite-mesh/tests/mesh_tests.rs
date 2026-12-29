use std::collections::BTreeMap;

use glam::Vec3;
use pixelsprite_core::*;
use pixelsprite_mesh::*;

fn spec_with_single_part(shape: ShapeKind, bone: BoneTag, mirror_x: bool) -> MonsterSpec {
    let mut palette_groups = BTreeMap::new();
    palette_groups.insert("skin".to_string(), "#8a3b4f".to_string());
    MonsterSpec {
        schema_version: SCHEMA_VERSION,
        id: "test_monster".to_string(),
        archetype: Archetype::Biped,
        seed: 0,
        palette_groups,
        material_finishes: BTreeMap::new(),
        effects: Vec::new(),
        parts: vec![PartSpec {
            id: "part_0".to_string(),
            shape,
            bone,
            pos: [0.0, 0.5, 0.0],
            rot: [0.0, 0.0, 0.0],
            size: [0.6, 0.8, 0.4],
            mat: "skin".to_string(),
            mirror_x,
            outline: OutlineMode::Full,
            pivot_override: None,
            emissive: false,
            taper: [1.0, 1.0],
            bend: 0.0,
        }],
    }
}

#[test]
fn all_nine_primitives_produce_valid_closed_outward_normals_and_fit_bounds() {
    let shapes = [
        ShapeKind::Sphere,
        ShapeKind::Ellipsoid,
        ShapeKind::Box,
        ShapeKind::RoundedBox,
        ShapeKind::Cylinder,
        ShapeKind::Capsule,
        ShapeKind::Cone,
        ShapeKind::Torus,
        ShapeKind::Prism,
    ];
    for shape in shapes {
        let mut spec = spec_with_single_part(shape, BoneTag::Torso, false);
        spec.parts[0].pos = [0.0, 0.0, 0.0];
        spec.parts[0].size = [0.6, 0.8, 0.4];
        let mesh = build_monster_mesh(&spec).expect("mesh");
        let part = &mesh.parts[0];
        assert!(!part.vertices.is_empty(), "{shape:?} empty vertices");
        assert!(!part.triangles.is_empty(), "{shape:?} empty triangles");

        let (min, max) = aabb_of(&part.vertices);
        let extent = max - min;
        assert!(
            (extent.x - 0.6).abs() < 0.08,
            "{shape:?} x extent {extent:?}"
        );
        assert!(
            (extent.y - 0.8).abs() < 0.08,
            "{shape:?} y extent {extent:?}"
        );
        assert!(
            (extent.z - 0.4).abs() < 0.08,
            "{shape:?} z extent {extent:?}"
        );

        let signed_vol: f32 = part
            .triangles
            .iter()
            .map(|t| {
                let a = part.vertices[t.indices[0] as usize].pos;
                let b = part.vertices[t.indices[1] as usize].pos;
                let c = part.vertices[t.indices[2] as usize].pos;
                a.dot(b.cross(c)) / 6.0
            })
            .sum();
        assert!(
            signed_vol > 0.0,
            "shape {shape:?} has inverted winding: {signed_vol}"
        );

        for t in &part.triangles {
            let va = &part.vertices[t.indices[0] as usize];
            let vb = &part.vertices[t.indices[1] as usize];
            let vc = &part.vertices[t.indices[2] as usize];
            let face_n = (vb.pos - va.pos).cross(vc.pos - va.pos);
            if face_n.length_squared() > 1e-10 {
                let avg_vn = (va.normal + vb.normal + vc.normal).normalize_or_zero();
                assert!(
                    face_n.normalize().dot(avg_vn) > 0.0,
                    "shape {shape:?} triangle face normal disagrees with vertex normals"
                );
            }
        }

        for v in &part.vertices {
            assert!(
                (v.normal.length() - 1.0).abs() < 1e-3,
                "shape {shape:?} non-unit normal {:?}",
                v.normal
            );
        }
    }
}

#[test]
fn mirror_x_swaps_sided_bones_keeps_non_sided_and_preserves_outward_winding() {
    assert_eq!(expand_mirror_bone(BoneTag::ArmL), BoneTag::ArmR);
    assert_eq!(expand_mirror_bone(BoneTag::ArmR), BoneTag::ArmL);
    assert_eq!(expand_mirror_bone(BoneTag::LegL), BoneTag::LegR);
    assert_eq!(expand_mirror_bone(BoneTag::LegR), BoneTag::LegL);
    assert_eq!(expand_mirror_bone(BoneTag::WingL), BoneTag::WingR);
    assert_eq!(expand_mirror_bone(BoneTag::WingR), BoneTag::WingL);

    for preserved in [
        BoneTag::Root,
        BoneTag::Torso,
        BoneTag::Head,
        BoneTag::Tail,
        BoneTag::Eye,
        BoneTag::Horn,
        BoneTag::Weapon,
    ] {
        assert_eq!(expand_mirror_bone(preserved), preserved);
    }

    assert_eq!(mirror_euler_deg([10.0, 15.0, -25.0]), [10.0, -15.0, 25.0]);

    let mut spec = spec_with_single_part(ShapeKind::Cone, BoneTag::Horn, true);
    spec.parts[0].pos = [0.14, 1.24, 0.05];
    spec.parts[0].rot = [10.0, 15.0, -25.0];
    spec.parts[0].pivot_override = Some([0.10, 1.10, 0.0]);
    let mesh = build_monster_mesh(&spec).expect("mesh");
    assert_eq!(mesh.parts.len(), 2);
    assert_eq!(mesh.parts[0].part_id, 0);
    assert_eq!(mesh.parts[1].part_id, 1);
    assert_eq!(mesh.parts[0].name, "part_0");
    assert_eq!(mesh.parts[1].name, "part_0_mirror");
    assert_eq!(mesh.parts[0].bone, BoneTag::Horn);
    assert_eq!(mesh.parts[1].bone, BoneTag::Horn);
    assert_eq!(
        mesh.parts[1].pivot_override,
        Some(Vec3::new(-0.10, 1.10, 0.0))
    );

    let (min_l, max_l) = aabb_of(&mesh.parts[0].vertices);
    let (min_r, max_r) = aabb_of(&mesh.parts[1].vertices);
    let cx_l = (min_l.x + max_l.x) * 0.5;
    let cx_r = (min_r.x + max_r.x) * 0.5;
    assert!((cx_l + cx_r).abs() < 1e-4);

    let c = (min_r + max_r) * 0.5;
    let p = &mesh.parts[1];
    let vol: f32 = p
        .triangles
        .iter()
        .map(|t| {
            let a = p.vertices[t.indices[0] as usize].pos - c;
            let b = p.vertices[t.indices[1] as usize].pos - c;
            let d = p.vertices[t.indices[2] as usize].pos - c;
            a.dot(b.cross(d)) / 6.0
        })
        .sum();
    assert!(vol > 0.0, "mirrored part winding flipped: {vol}");

    // Also verify sided bone swap on full build
    let mut arm_spec = spec_with_single_part(ShapeKind::Capsule, BoneTag::ArmL, true);
    arm_spec.parts[0].pos = [0.3, 0.7, 0.0];
    let arm_mesh = build_monster_mesh(&arm_spec).expect("arm mesh");
    assert_eq!(arm_mesh.parts[0].bone, BoneTag::ArmL);
    assert_eq!(arm_mesh.parts[1].bone, BoneTag::ArmR);
}

#[test]
fn material_ids_are_deterministic_in_btreemap_order() {
    let mut spec = spec_with_single_part(ShapeKind::Box, BoneTag::Torso, false);
    spec.palette_groups
        .insert("zebra".to_string(), "#112233".to_string());
    spec.palette_groups
        .insert("alpha".to_string(), "#445566".to_string());
    spec.parts[0].mat = "zebra".to_string();

    let mesh = build_monster_mesh(&spec).expect("mesh");
    let names: Vec<&str> = mesh.materials.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, vec!["alpha", "skin", "zebra"]);
    assert_eq!(mesh.materials[0].id, 0);
    assert_eq!(mesh.materials[1].id, 1);
    assert_eq!(mesh.materials[2].id, 2);
    assert_eq!(mesh.parts[0].material_id, 2);
    assert_eq!(mesh.materials[2].base_rgb, [0x11, 0x22, 0x33]);
}

#[test]
fn taper_and_bend_deform_geometry_and_keep_unit_normals() {
    // Slender horn/tail proportions ensure bend scales by physical height (0.6), not thickness (0.1).
    let mut spec = spec_with_single_part(ShapeKind::Cylinder, BoneTag::Horn, false);
    spec.parts[0].pos = [0.0, 0.0, 0.0];
    spec.parts[0].size = [0.1, 0.6, 0.1];
    spec.parts[0].taper = [1.4, 0.4];
    spec.parts[0].bend = 45.0;
    spec.material_finishes
        .insert("skin".to_string(), MaterialFinish::Metal);

    let mesh = build_monster_mesh(&spec).expect("deformed mesh");
    let part = &mesh.parts[0];
    assert_eq!(part.finish, MaterialFinish::Metal);
    let (_, max) = aabb_of(&part.vertices);
    assert!(
        max.z > 0.075,
        "expected physical bend +Z displacement proportional to height 0.6, got {}",
        max.z
    );
    for v in &part.vertices {
        assert!((v.normal.length() - 1.0).abs() < 1e-3);
    }
}
