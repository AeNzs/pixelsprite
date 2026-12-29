use std::collections::BTreeMap;
use std::fs;

use pixelsprite_core::{BoneTag, OutlineMode, PartSpec, ShapeKind};
use pixelsprite_world::{
    generate_parallax_layers, generate_tileset, render_and_export_world, BuildingAnimStyle,
    BuildingSpec, ParallaxSpec, ScenePlacement, TilesetSpec, WorldSpec, WORLD_SCHEMA_VERSION,
};

fn sample_world() -> WorldSpec {
    let mut pal = BTreeMap::new();
    pal.insert("stone".to_string(), "#4c4852".to_string());
    pal.insert("glow".to_string(), "#c855ff".to_string());

    WorldSpec {
        schema_version: WORLD_SCHEMA_VERSION,
        id: "test_world".to_string(),
        title: "Test World".to_string(),
        seed: 7,
        parallax: ParallaxSpec {
            width: 640,
            height: 360,
            sky_ramp: [
                "#120b1c".to_string(),
                "#2e1424".to_string(),
                "#6e2524".to_string(),
                "#c95b2b".to_string(),
            ],
            far_color: "#221626".to_string(),
            mid_color: "#2b1d24".to_string(),
            near_color: "#1b141a".to_string(),
            ember_color: "#ff7e29".to_string(),
            moon_color: "#d93b3b".to_string(),
        },
        tileset: TilesetSpec {
            tile_size: 32,
            top_ramp: [
                "#3a3136".to_string(),
                "#5c4e50".to_string(),
                "#8a6b58".to_string(),
            ],
            stone_ramp: [
                "#211d26".to_string(),
                "#3d3845".to_string(),
                "#615a6b".to_string(),
            ],
            wood_ramp: [
                "#2e1f18".to_string(),
                "#573828".to_string(),
                "#82583d".to_string(),
            ],
            emissive_color: "#ff8c24".to_string(),
            summon_color: "#c855ff".to_string(),
        },
        buildings: vec![BuildingSpec {
            id: "test_altar".to_string(),
            title: "Test Altar".to_string(),
            size: 64,
            frames: 4,
            elevation_deg: 6.0,
            yaw_deg: 0.0,
            anim_style: BuildingAnimStyle::SummonPulse,
            palette_groups: pal,
            material_finishes: BTreeMap::new(),
            parts: vec![
                PartSpec {
                    id: "base".to_string(),
                    shape: ShapeKind::Box,
                    bone: BoneTag::Torso,
                    pos: [0.0, 0.15, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    size: [0.9, 0.3, 0.6],
                    mat: "stone".to_string(),
                    mirror_x: false,
                    outline: OutlineMode::Full,
                    pivot_override: None,
                    emissive: false,
                    taper: [1.0, 1.0],
                    bend: 0.0,
                },
                PartSpec {
                    id: "core".to_string(),
                    shape: ShapeKind::Sphere,
                    bone: BoneTag::Torso,
                    pos: [0.0, 0.6, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    size: [0.35, 0.35, 0.35],
                    mat: "glow".to_string(),
                    mirror_x: false,
                    outline: OutlineMode::None,
                    pivot_override: None,
                    emissive: true,
                    taper: [1.0, 1.0],
                    bend: 0.0,
                },
            ],
            platform_tops: vec![],
            door_rect: None,
        }],
        scene_layout: vec![ScenePlacement {
            building_id: "test_altar".to_string(),
            x_px: 260,
            y_offset_px: 0,
        }],
    }
}

#[test]
fn parallax_layers_are_hd_16_9_and_horizontally_seamless() {
    let spec = sample_world();
    let layers = generate_parallax_layers(&spec.parallax, spec.seed).expect("parallax");
    assert_eq!(layers.sky.dimensions(), (640, 360));
    assert_eq!(layers.far.dimensions(), (640, 360));
    assert_eq!(layers.mid.dimensions(), (640, 360));
    assert_eq!(layers.near.dimensions(), (640, 360));

    // Verify far layer ridge wraps cleanly across the seam.
    let mut seam_alpha_diff = 0u32;
    for y in 0..360 {
        let a = layers.far.get_pixel(0, y)[3];
        let b = layers.far.get_pixel(639, y)[3];
        seam_alpha_diff += a.abs_diff(b) as u32;
    }
    assert!(
        seam_alpha_diff < 255 * 10,
        "far seam diff={seam_alpha_diff}"
    );
}

#[test]
fn tileset_exports_24_tiles_of_32px() {
    let spec = sample_world();
    let ts = generate_tileset(&spec.tileset).expect("tileset");
    assert_eq!(ts.tiles.len(), 24);
    assert_eq!(ts.image.dimensions(), (256, 96));
}

#[test]
fn full_world_bundle_exports_all_artifacts() {
    let spec = sample_world();
    let root = std::env::temp_dir().join(format!("pixelsprite_world_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let res = render_and_export_world(&spec, &root).expect("export world");
    assert!(res.validation.ok);
    assert_eq!(res.validation.width, 640);
    assert_eq!(res.validation.height, 360);
    assert_eq!(res.validation.parallax_layers, 4);
    assert_eq!(res.validation.tile_count, 24);
    assert_eq!(res.validation.building_count, 1);
    assert!(root.join("parallax/layer_0_sky.png").is_file());
    assert!(root.join("parallax/layer_3_near.png").is_file());
    assert!(root.join("tileset/tileset.png").is_file());
    assert!(root.join("tileset/tileset.json").is_file());
    assert!(root.join("buildings/test_altar/atlas.png").is_file());
    assert!(root.join("review.png").is_file());
    assert!(root.join("preview.html").is_file());
    let _ = fs::remove_dir_all(&root);
}
