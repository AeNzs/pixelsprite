use std::collections::{BTreeMap, BTreeSet};

use glam::Vec3;
use pixelsprite_core::{
    AnimationKind, Archetype, BoneTag, DirectionSpec, MonsterSpec, OutlineMode, OutlineStyle,
    PartSpec, RenderPreset, ShapeKind, SCHEMA_VERSION,
};
use pixelsprite_mesh::build_monster_mesh;
use pixelsprite_pixel::{process_frames, quantize_global_palette, shade_and_outline, PixelFrame};
use pixelsprite_render::{render_all_frames, GBuffer};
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
    }
}

fn small_spec_with_3_materials() -> MonsterSpec {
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
        id: "imp_pixel_test".to_string(),
        archetype: Archetype::Biped,
        seed: 0,
        palette_groups,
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
        ],
    }
}

fn solid_quad_gbuffer(
    width: u32,
    height: u32,
    x_range: std::ops::RangeInclusive<u32>,
    y_range: std::ops::RangeInclusive<u32>,
    color: [u8; 3],
    outline: OutlineMode,
) -> GBuffer {
    let len = (width * height) as usize;
    let mut g = GBuffer {
        width,
        height,
        color_base: vec![[0, 0, 0]; len],
        depth: vec![f32::NEG_INFINITY; len],
        normal: vec![Vec3::ZERO; len],
        material_id: vec![0; len],
        part_id: vec![u16::MAX; len],
        outline_mode: vec![OutlineMode::None; len],
        emissive: vec![false; len],
        alpha: vec![0; len],
    };
    let n = Vec3::new(-0.3, 0.5, 0.8).normalize();
    for y in y_range {
        for x in x_range.clone() {
            let idx = (y * width + x) as usize;
            g.color_base[idx] = color;
            g.depth[idx] = 1.0;
            g.normal[idx] = n;
            g.material_id[idx] = 1;
            g.part_id[idx] = 1;
            g.outline_mode[idx] = outline;
            g.alpha[idx] = 255;
        }
    }
    g
}

#[test]
fn three_tier_shading_preserves_exact_colors_when_under_palette_budget() {
    let spec = small_spec_with_3_materials();
    let preset = RenderPreset::default();
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(spec.archetype, &mesh);
    let (_framing, rendered) = render_all_frames(&mesh, &rig, &preset);

    let set = process_frames(&rendered, &preset);
    assert!(!set.quantized);
    assert!(set.palette.len() <= 64);
    assert_eq!(set.transparent_index, 0);
    assert_eq!(set.palette[set.transparent_index], [0, 0, 0, 0]);

    let palette_set: BTreeSet<[u8; 4]> = set.palette.iter().copied().collect();
    for f in &set.frames {
        for px in &f.rgba {
            assert!(px[3] == 0 || px[3] == 255);
            if px[3] == 0 {
                assert_eq!(*px, [0, 0, 0, 0]);
            }
            assert!(palette_set.contains(px));
        }
    }
}

#[test]
fn adaptive_quantizer_caps_over_63_opaque_colors_deterministically() {
    let mut rgba = vec![[0, 0, 0, 0]; 16 * 16];
    for (i, slot) in rgba.iter_mut().enumerate().take(100) {
        *slot = [
            ((i * 17) % 256) as u8,
            ((i * 31) % 256) as u8,
            ((i * 53) % 256) as u8,
            255,
        ];
    }
    let frames = vec![PixelFrame {
        animation: AnimationKind::Idle,
        direction: DirectionSpec {
            name: "front".to_string(),
            yaw_deg: 0.0,
        },
        frame_index: 0,
        width: 16,
        height: 16,
        rgba,
    }];

    let q1 = quantize_global_palette(frames.clone(), 63);
    let q2 = quantize_global_palette(frames, 63);
    assert!(q1.quantized);
    assert_eq!(q1.transparent_index, 0);
    assert_eq!(q1.palette[0], [0, 0, 0, 0]);
    assert!(q1.palette.len() <= 64);
    assert_eq!(q1.palette, q2.palette);
    assert_eq!(q1.frames[0].rgba, q2.frames[0].rgba);

    let unique_opaque: BTreeSet<[u8; 4]> = q1.frames[0]
        .rgba
        .iter()
        .copied()
        .filter(|p| p[3] == 255)
        .collect();
    assert!(unique_opaque.len() <= 63);
}

#[test]
fn outline_none_protects_eye_pixels_from_silhouette_and_interior_outlines() {
    let mut g = solid_quad_gbuffer(12, 12, 2..=9, 2..=9, [200, 100, 100], OutlineMode::Full);
    // 2x2 eye with OutlineMode::None in front of body (depth diff 0.5 > 0.12)
    for y in 5..=6 {
        for x in 5..=6 {
            let idx = (y * 12 + x) as usize;
            g.color_base[idx] = [255, 240, 100];
            g.material_id[idx] = 2;
            g.part_id[idx] = 2;
            g.outline_mode[idx] = OutlineMode::None;
            g.depth[idx] += 0.5;
        }
    }
    // Also place an eye pixel on the outer edge (x=1, y=5) to verify OutlineMode::None does not get a silhouette outline
    let edge_eye_idx = (5 * 12 + 1) as usize;
    g.color_base[edge_eye_idx] = [255, 240, 100];
    g.depth[edge_eye_idx] = 1.5;
    g.normal[edge_eye_idx] = Vec3::new(-0.3, 0.5, 0.8).normalize();
    g.material_id[edge_eye_idx] = 2;
    g.part_id[edge_eye_idx] = 2;
    g.outline_mode[edge_eye_idx] = OutlineMode::None;
    g.alpha[edge_eye_idx] = 255;

    let out = shade_and_outline(&g, &RenderPreset::default());

    for y in 5..=6 {
        for x in 5..=6 {
            let p = out[(y * 12 + x) as usize];
            assert!(p[0] > 180 && p[1] > 160, "eye pixel darkened: {p:?}");
            assert_eq!(p[3], 255);
        }
    }
    // Neighbor at x=0, y=5 next to OutlineMode::None must remain transparent
    assert_eq!(out[(5 * 12) as usize], [0, 0, 0, 0]);
    // Body pixel adjacent to eye should not be darkened by OutlineMode::None neighbor
    assert!(out[(4 * 12 + 5) as usize][0] > 150);
}

#[test]
fn interior_outline_respects_depth_threshold_0_12() {
    let mut g_below = solid_quad_gbuffer(10, 10, 2..=7, 2..=7, [180, 120, 100], OutlineMode::Full);
    // Part 2 slightly in front by 0.10 (<= 0.12) with same normal -> no interior outline
    for y in 4..=5 {
        for x in 4..=5 {
            let idx = (y * 10 + x) as usize;
            g_below.part_id[idx] = 2;
            g_below.depth[idx] += 0.10;
        }
    }
    let out_below = shade_and_outline(&g_below, &RenderPreset::default());
    // Pixel (3, 4) belongs to part 1, adjacent to part 2 at (4, 4), depth diff 0.10 <= 0.12
    assert!(out_below[(4 * 10 + 3) as usize][0] > 150);

    let mut g_above = solid_quad_gbuffer(10, 10, 2..=7, 2..=7, [180, 120, 100], OutlineMode::Full);
    // Part 2 in front by 0.20 (> 0.12) -> interior outline drawn on part 1 pixel (3, 4)
    for y in 4..=5 {
        for x in 4..=5 {
            let idx = (y * 10 + x) as usize;
            g_above.part_id[idx] = 2;
            g_above.depth[idx] += 0.20;
        }
    }
    let out_above = shade_and_outline(&g_above, &RenderPreset::default());
    let crease = out_above[(4 * 10 + 3) as usize];
    assert!(
        crease[0] < 80,
        "expected dark interior crease, got {crease:?}"
    );
}

#[test]
fn single_dark_ink_produces_exact_ink_color_on_silhouette() {
    let g = solid_quad_gbuffer(12, 12, 3..=8, 3..=8, [160, 180, 200], OutlineMode::Full);
    let ink = [17, 23, 41];
    let preset = RenderPreset {
        outline_style: OutlineStyle::SingleDarkInk,
        single_ink_color: ink,
        ..RenderPreset::default()
    };

    let out = shade_and_outline(&g, &preset);

    // 4-connected silhouette neighbors around 3..=8 should have exact ink color
    for x in 3..=8 {
        assert_eq!(out[(2 * 12 + x) as usize], [ink[0], ink[1], ink[2], 255]);
        assert_eq!(out[(9 * 12 + x) as usize], [ink[0], ink[1], ink[2], 255]);
    }
    for y in 3..=8 {
        assert_eq!(out[(y * 12 + 2) as usize], [ink[0], ink[1], ink[2], 255]);
        assert_eq!(out[(y * 12 + 9) as usize], [ink[0], ink[1], ink[2], 255]);
    }
    // Corner (2, 2) is only diagonally adjacent, so it remains transparent
    assert_eq!(out[(2 * 12 + 2) as usize], [0, 0, 0, 0]);
}

#[test]
fn emissive_pixels_stay_bright_even_when_facing_away_from_light() {
    let mut g = solid_quad_gbuffer(10, 10, 3..=6, 3..=6, [220, 80, 100], OutlineMode::None);
    for y in 3..=6 {
        for x in 3..=6 {
            let idx = (y * 10 + x) as usize;
            g.normal[idx] = Vec3::new(0.8, -0.8, -0.2).normalize();
            g.emissive[idx] = true;
        }
    }
    let out = shade_and_outline(&g, &RenderPreset::default());
    let p = out[(4 * 10 + 4) as usize];
    assert!(
        p[0] >= 220 && p[1] >= 80 && p[2] >= 100,
        "emissive darkened: {p:?}"
    );
}

#[test]
fn ground_shadow_draws_under_sprite_within_safe_bounds_without_touching_opaque() {
    let spec = small_spec_with_3_materials();
    let preset = RenderPreset {
        ground_shadow: true,
        ..RenderPreset::default()
    };
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(spec.archetype, &mesh);
    let (_framing, rendered) = render_all_frames(&mesh, &rig, &preset);
    let set = process_frames(&rendered, &preset);
    let f = &set.frames[0];
    let shadow = [22, 24, 38, 255];
    let shadow_count = f.rgba.iter().filter(|&&p| p == shadow).count();
    assert!(shadow_count > 0, "expected visible ground contact shadow");
    for y in 0..f.height {
        for x in 0..f.width {
            if f.rgba[(y * f.width + x) as usize] == shadow {
                assert!(x >= 1 && x < f.width - 1 && y >= 1 && y < f.height - 1);
            }
        }
    }
}
