use std::collections::BTreeMap;

use pixelsprite_core::*;

fn minimal_valid_spec() -> MonsterSpec {
    let mut palette_groups = BTreeMap::new();
    palette_groups.insert("skin".to_string(), "#8a3b4f".to_string());
    palette_groups.insert("eye".to_string(), "#ffe066".to_string());
    MonsterSpec {
        schema_version: SCHEMA_VERSION,
        id: "imp_001".to_string(),
        archetype: Archetype::Biped,
        seed: 0,
        palette_groups,
        material_finishes: BTreeMap::new(),
        effects: Vec::new(),
        parts: vec![
            PartSpec {
                id: "body".to_string(),
                shape: ShapeKind::Ellipsoid,
                bone: BoneTag::Torso,
                pos: [0.0, 0.55, 0.0],
                rot: [0.0, 0.0, 0.0],
                size: [0.48, 0.52, 0.36],
                mat: "skin".to_string(),
                mirror_x: false,
                outline: OutlineMode::Full,
                pivot_override: None,
                emissive: false,
                taper: [1.0, 1.0],
                bend: 0.0,
            },
            PartSpec {
                id: "eye".to_string(),
                shape: ShapeKind::Sphere,
                bone: BoneTag::Eye,
                pos: [0.11, 1.02, 0.20],
                rot: [0.0, 0.0, 0.0],
                size: [0.09, 0.10, 0.06],
                mat: "eye".to_string(),
                mirror_x: true,
                outline: OutlineMode::None,
                pivot_override: None,
                emissive: false,
                taper: [1.0, 1.0],
                bend: 0.0,
            },
        ],
    }
}

#[test]
fn parses_compact_example_spec_from_design_doc() {
    let json = r##"{
      "schema_version": 1,
      "id": "imp_001",
      "archetype": "biped",
      "palette_groups": { "skin": "#8a3b4f", "eye": "#ffe066" },
      "parts": [
        { "id": "body", "shape": "ellipsoid", "bone": "torso", "pos": [0, 0.55, 0], "size": [0.48, 0.52, 0.36], "mat": "skin" },
        { "id": "eye", "shape": "sphere", "bone": "eye", "pos": [0.11, 1.02, 0.20], "size": [0.09, 0.10, 0.06], "mat": "eye", "mirror_x": true, "outline": "none" }
      ]
    }"##;
    let spec: MonsterSpec = serde_json::from_str(json).expect("valid json");
    assert!(validate_spec(&spec).is_ok());
    assert_eq!(spec.seed, 0);
    assert_eq!(spec.parts[0].rot, [0.0, 0.0, 0.0]);
    assert_eq!(spec.parts[0].outline, OutlineMode::Full);
    assert!(!spec.parts[0].mirror_x);
    assert_eq!(spec.parts[0].pivot_override, None);
    assert_eq!(OutlineMode::default(), OutlineMode::Full);
    assert_eq!(OutlineStyle::default(), OutlineStyle::TintedDark);
}

#[test]
fn rejects_path_traversal_invalid_chars_and_windows_reserved_ids() {
    let long_id = "a".repeat(65);
    let bad_ids = [
        "",
        ".",
        "..",
        "../evil",
        "a/b",
        "a\\b",
        "bad:name",
        "name*",
        "name?",
        "name\"q",
        "name<1",
        "name>1",
        "name|1",
        "bad space",
        "bad\tctrl",
        long_id.as_str(),
        "CON",
        "con",
        "PRN",
        "prn",
        "AUX",
        "aux",
        "NUL",
        "nul",
        "COM1",
        "com5",
        "COM9",
        "LPT1",
        "lpt4",
        "LPT9",
    ];
    for bad_id in bad_ids {
        let mut spec = minimal_valid_spec();
        spec.id = bad_id.to_string();
        assert!(
            validate_spec(&spec).is_err(),
            "expected error for id {bad_id:?}"
        );
    }

    let ok_64 = "a".repeat(64);
    for good_id in ["imp_001", "A-Z_09", "CON1", "COM0", "NUL_1", ok_64.as_str()] {
        let mut spec = minimal_valid_spec();
        spec.id = good_id.to_string();
        assert!(
            validate_spec(&spec).is_ok(),
            "expected valid id {good_id:?}"
        );
    }
}

#[test]
fn rejects_invalid_spec_fields() {
    let mut bad_ver = minimal_valid_spec();
    bad_ver.schema_version = 2;
    assert!(matches!(
        validate_spec(&bad_ver),
        Err(CoreError::UnsupportedSchemaVersion(2))
    ));

    let mut empty_pal = minimal_valid_spec();
    empty_pal.palette_groups.clear();
    assert!(matches!(
        validate_spec(&empty_pal),
        Err(CoreError::EmptyPalette)
    ));

    for bad_hex in [
        "", "#12345", "8a3b4f", "#gggggg", "#1234567", "#0é000", "#+a+b+c", "#-1-2-3",
    ] {
        assert!(parse_hex_color(bad_hex).is_err(), "hex {bad_hex:?}");
        let mut spec = minimal_valid_spec();
        spec.palette_groups
            .insert("skin".to_string(), bad_hex.to_string());
        assert!(validate_spec(&spec).is_err());
    }

    let mut empty_parts = minimal_valid_spec();
    empty_parts.parts.clear();
    assert!(matches!(
        validate_spec(&empty_parts),
        Err(CoreError::EmptyParts)
    ));

    let mut dup_part = minimal_valid_spec();
    dup_part.parts[1].id = "body".to_string();
    assert!(matches!(
        validate_spec(&dup_part),
        Err(CoreError::DuplicatePartId(_))
    ));

    let mut unknown_mat = minimal_valid_spec();
    unknown_mat.parts[0].mat = "missing_mat".to_string();
    assert!(matches!(
        validate_spec(&unknown_mat),
        Err(CoreError::UnknownMaterial(_))
    ));

    let mut bad_size = minimal_valid_spec();
    bad_size.parts[0].size = [0.0, 0.5, 0.5];
    assert!(validate_spec(&bad_size).is_err());
    bad_size.parts[0].size = [5.1, 0.5, 0.5];
    assert!(validate_spec(&bad_size).is_err());
    bad_size.parts[0].size = [f32::NAN, 0.5, 0.5];
    assert!(validate_spec(&bad_size).is_err());
    bad_size.parts[0].size = [f32::INFINITY, 0.5, 0.5];
    assert!(validate_spec(&bad_size).is_err());

    let mut bad_pos = minimal_valid_spec();
    bad_pos.parts[0].pos = [5.5, 0.0, 0.0];
    assert!(validate_spec(&bad_pos).is_err());
    bad_pos.parts[0].pos = [f32::NEG_INFINITY, 0.0, 0.0];
    assert!(validate_spec(&bad_pos).is_err());

    let mut bad_rot = minimal_valid_spec();
    bad_rot.parts[0].rot = [361.0, 0.0, 0.0];
    assert!(validate_spec(&bad_rot).is_err());
    bad_rot.parts[0].rot = [f32::NAN, 0.0, 0.0];
    assert!(validate_spec(&bad_rot).is_err());

    let mut bad_pivot = minimal_valid_spec();
    bad_pivot.parts[0].pivot_override = Some([-5.1, 0.0, 0.0]);
    assert!(validate_spec(&bad_pivot).is_err());
    bad_pivot.parts[0].pivot_override = Some([0.0, f32::NAN, 0.0]);
    assert!(validate_spec(&bad_pivot).is_err());
}

#[test]
fn default_preset_produces_105_frames_and_deterministic_hashes() {
    let preset = RenderPreset::default();
    assert!(validate_preset(&preset).is_ok());
    assert_eq!(preset.sprite_size, 64);
    assert_eq!(preset.camera_elevation_deg, 25.0);
    assert_eq!(preset.directions.len(), 5);
    assert_eq!(preset.animations.len(), 6);
    assert_eq!(preset.max_opaque_colors, 63);
    assert_eq!(preset.max_atlas_dim, 2048);
    assert_eq!(preset.margin_bottom_px, 2);
    assert_eq!(preset.margin_top_px, 2);
    assert_eq!(preset.margin_side_px, 2);
    assert!(!preset.vary_seed);
    assert_eq!(preset.shading, ShadingMode::Toon3Dither);
    assert_eq!(preset.supersample, 2);

    let total: u32 = preset.animations.iter().map(|a| a.frame_count).sum::<u32>()
        * preset.directions.len() as u32;
    assert_eq!(total, 105);

    let dirs8 = default_directions_8();
    assert_eq!(dirs8.len(), 8);
    let yaws: Vec<f32> = dirs8.iter().map(|d| d.yaw_deg).collect();
    assert_eq!(
        yaws,
        vec![0.0, 45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0]
    );

    let spec = minimal_valid_spec();
    let s1 = spec_hash(&spec).expect("spec hash");
    let s2 = spec_hash(&spec).expect("spec hash");
    assert_eq!(s1, s2);

    let h1 = effective_hash(&spec, &preset, GENERATOR_VERSION).expect("hash");
    let h2 = effective_hash(&spec, &preset, GENERATOR_VERSION).expect("hash");
    let h3 = effective_hash(&spec, &preset, "0.2.0").expect("hash");
    let h4 = effective_hash_with_rev(&spec, &preset, GENERATOR_VERSION, PIPELINE_REV + 1)
        .expect("hash rev");
    assert_eq!(h1, h2);
    assert_ne!(h1, h3);
    assert_ne!(h1, h4);
    assert_eq!(blake3_hex(b"pixelsprite"), blake3_hex(b"pixelsprite"));
}

#[test]
fn validates_preset_constraints() {
    for valid_size in [32, 64, 128, 256] {
        let p = RenderPreset {
            sprite_size: valid_size,
            ..Default::default()
        };
        assert!(validate_preset(&p).is_ok());
    }
    for invalid_size in [16, 48, 512] {
        let p = RenderPreset {
            sprite_size: invalid_size,
            ..Default::default()
        };
        assert!(validate_preset(&p).is_err());
    }

    let mut bad_el = RenderPreset {
        camera_elevation_deg: 90.0,
        ..Default::default()
    };
    assert!(validate_preset(&bad_el).is_err());
    bad_el.camera_elevation_deg = f32::NAN;
    assert!(validate_preset(&bad_el).is_err());

    let mut bad_colors = RenderPreset {
        max_opaque_colors: 0,
        ..Default::default()
    };
    assert!(validate_preset(&bad_colors).is_err());
    bad_colors.max_opaque_colors = 64;
    assert!(validate_preset(&bad_colors).is_err());
    bad_colors.max_opaque_colors = 1;
    assert!(validate_preset(&bad_colors).is_ok());
    bad_colors.max_opaque_colors = 63;
    assert!(validate_preset(&bad_colors).is_ok());

    let bad_atlas = RenderPreset {
        max_atlas_dim: 32,
        ..Default::default()
    };
    assert!(validate_preset(&bad_atlas).is_err());

    let bad_margin = RenderPreset {
        margin_side_px: 32,
        ..Default::default()
    };
    assert!(validate_preset(&bad_margin).is_err());

    let bad_margin_v = RenderPreset {
        margin_top_px: 32,
        margin_bottom_px: 32,
        ..Default::default()
    };
    assert!(validate_preset(&bad_margin_v).is_err());

    let bad_ss = RenderPreset {
        supersample: 3,
        ..Default::default()
    };
    assert!(validate_preset(&bad_ss).is_err());

    let mut bad_mirror = minimal_valid_spec();
    bad_mirror.parts[1].pos[0] = 0.0;
    assert!(validate_spec(&bad_mirror).is_err());

    let mut bad_taper = minimal_valid_spec();
    bad_taper.parts[0].taper = [0.01, 1.0];
    assert!(validate_spec(&bad_taper).is_err());

    let mut bad_bend = minimal_valid_spec();
    bad_bend.parts[0].bend = 200.0;
    assert!(validate_spec(&bad_bend).is_err());

    let mut bad_finish = minimal_valid_spec();
    bad_finish
        .material_finishes
        .insert("nonexistent".to_string(), MaterialFinish::Metal);
    assert!(validate_spec(&bad_finish).is_err());
}

#[test]
fn seed_variation_is_deterministic_and_preserves_valid_hex() {
    let mut s1 = minimal_valid_spec();
    s1.palette_groups
        .insert("black".to_string(), "#000000".to_string());
    s1.palette_groups
        .insert("white".to_string(), "#ffffff".to_string());
    s1.seed = 99;
    let v1 = apply_seed_variation(&s1).expect("vary");
    let v2 = apply_seed_variation(&s1).expect("vary");
    assert_eq!(v1.palette_groups, v2.palette_groups);
    assert!(validate_spec(&v1).is_ok());

    let mut s2 = s1.clone();
    s2.seed = 100;
    let v3 = apply_seed_variation(&s2).expect("vary");
    assert_ne!(v1.palette_groups, v3.palette_groups);
}

#[test]
fn sidescroller_preset_preserves_default_and_defines_11_anims() {
    let base = RenderPreset::default();
    assert_eq!(base.animations.len(), 6);
    assert_eq!(base.directions.len(), 5);
    assert!((base.camera_elevation_deg - 25.0).abs() < 1e-4);

    let sc = RenderPreset::sidescroller();
    assert!(validate_preset(&sc).is_ok());
    assert_eq!(sc.directions.len(), 1);
    assert_eq!(sc.directions[0].name, "side");
    assert!((sc.directions[0].yaw_deg - 90.0).abs() < 1e-4);
    assert!((sc.camera_elevation_deg - 8.0).abs() < 1e-4);
    assert_eq!(sc.animations.len(), 11);
    assert!(!sc.ground_shadow);

    let kinds: Vec<AnimationKind> = sc.animations.iter().map(|a| a.kind).collect();
    for expected in [
        AnimationKind::Jump,
        AnimationKind::Fall,
        AnimationKind::DodgeRoll,
        AnimationKind::GroundSlam,
        AnimationKind::LedgeGrab,
    ] {
        assert!(kinds.contains(&expected), "missing {expected:?}");
    }
    assert_eq!(
        serde_json::to_string(&AnimationKind::DodgeRoll).unwrap(),
        "\"dodge_roll\""
    );
    assert_eq!(
        serde_json::to_string(&AnimationKind::GroundSlam).unwrap(),
        "\"ground_slam\""
    );
    assert_eq!(
        serde_json::to_string(&AnimationKind::LedgeGrab).unwrap(),
        "\"ledge_grab\""
    );
}

fn minimal_valid_weapon() -> WeaponAttachmentSpec {
    let mut palette_groups = BTreeMap::new();
    palette_groups.insert("metal".to_string(), "#cfd8dc".to_string());
    WeaponAttachmentSpec {
        schema_version: SCHEMA_VERSION,
        id: "iron_sword".to_string(),
        palette_groups,
        material_finishes: BTreeMap::new(),
        parts: vec![PartSpec {
            id: "blade".to_string(),
            shape: ShapeKind::Box,
            bone: BoneTag::Weapon,
            pos: [0.0, 0.3, 0.0],
            rot: [0.0, 0.0, 0.0],
            size: [0.06, 0.45, 0.02],
            mat: "metal".to_string(),
            mirror_x: false,
            outline: OutlineMode::Full,
            pivot_override: None,
            emissive: false,
            taper: [1.0, 1.0],
            bend: 0.0,
        }],
    }
}

#[test]
fn merge_weapon_namespaces_materials_and_replaces_existing_weapon_parts() {
    let mut base = minimal_valid_spec();
    base.palette_groups
        .insert("metal".to_string(), "#444444".to_string());
    base.parts.push(PartSpec {
        id: "old_club".to_string(),
        shape: ShapeKind::Cylinder,
        bone: BoneTag::Weapon,
        pos: [0.2, 0.5, 0.0],
        rot: [0.0, 0.0, 0.0],
        size: [0.1, 0.4, 0.1],
        mat: "metal".to_string(),
        mirror_x: false,
        outline: OutlineMode::Full,
        pivot_override: None,
        emissive: false,
        taper: [1.0, 1.0],
        bend: 0.0,
    });

    let mut weapon = minimal_valid_weapon();
    weapon
        .material_finishes
        .insert("metal".to_string(), MaterialFinish::Metal);

    let merged = merge_weapon_attachment(&base, &weapon).expect("merge succeeds");
    assert_eq!(merged.id, format!("{}_{}", base.id, weapon.id));
    assert_eq!(
        merged.palette_groups.get("metal").map(String::as_str),
        Some("#444444")
    );
    assert_eq!(
        merged.palette_groups.get("wpn__metal").map(String::as_str),
        Some("#cfd8dc")
    );
    assert_eq!(
        merged.material_finishes.get("wpn__metal").copied(),
        Some(MaterialFinish::Metal)
    );
    assert!(!merged.parts.iter().any(|p| p.id == "old_club"));
    let blade = merged
        .parts
        .iter()
        .find(|p| p.id == "wpn__blade")
        .expect("merged blade part");
    assert_eq!(blade.mat, "wpn__metal");
    assert_eq!(blade.bone, BoneTag::Weapon);
    assert!(validate_spec(&merged).is_ok());
}

#[test]
fn validate_weapon_rejects_non_weapon_bone() {
    let mut weapon = minimal_valid_weapon();
    weapon.parts[0].bone = BoneTag::ArmR;
    assert!(matches!(
        validate_weapon_spec(&weapon),
        Err(CoreError::InvalidTransform(_))
    ));
}

#[test]
fn merge_weapon_rejects_combined_id_over_64_chars() {
    let mut base = minimal_valid_spec();
    base.id = "a".repeat(40);
    let mut weapon = minimal_valid_weapon();
    weapon.id = "b".repeat(30);
    assert!(matches!(
        merge_weapon_attachment(&base, &weapon),
        Err(CoreError::InvalidAssetId(_))
    ));
}

#[test]
fn validate_weapon_rejects_empty_parts_and_bad_hex() {
    let mut empty_parts = minimal_valid_weapon();
    empty_parts.parts.clear();
    assert!(matches!(
        validate_weapon_spec(&empty_parts),
        Err(CoreError::EmptyParts)
    ));

    let mut bad_hex = minimal_valid_weapon();
    bad_hex
        .palette_groups
        .insert("metal".to_string(), "not-hex".to_string());
    assert!(matches!(
        validate_weapon_spec(&bad_hex),
        Err(CoreError::InvalidHexColor(_))
    ));
}
