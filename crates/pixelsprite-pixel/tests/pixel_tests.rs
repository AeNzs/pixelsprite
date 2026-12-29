use std::collections::{BTreeMap, BTreeSet};

use glam::Vec3;
use pixelsprite_core::{
    AnimationKind, Archetype, BoneTag, DirectionSpec, MaterialFinish, MonsterSpec, OutlineMode,
    OutlineStyle, PartSpec, RenderPreset, ShadingMode, ShapeKind, SCHEMA_VERSION,
};
use pixelsprite_mesh::build_monster_mesh;
use pixelsprite_pixel::{
    process_frames, quantize_global_palette, quantize_global_palette_with_protected,
    shade_and_outline, PixelFrame,
};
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
        taper: [1.0, 1.0],
        bend: 0.0,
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
        finish: vec![MaterialFinish::Matte; len],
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

#[test]
fn ground_shadow_stays_anchored_per_direction_against_weapons_and_flying_wings() {
    let preset = RenderPreset {
        ground_shadow: true,
        ..RenderPreset::default()
    };

    // 1. Biped with an asymmetric weapon: shadow anchor is invariant across all animations
    // per direction and stays centered on the body footprint (not pulled toward the weapon).
    let mut armed = small_spec_with_3_materials();
    armed.parts.push(make_part(
        "arm_r",
        ShapeKind::Capsule,
        BoneTag::ArmR,
        [-0.30, 0.62, 0.0],
        [0.12, 0.32, 0.12],
        "skin",
        false,
    ));
    armed.parts.push(make_part(
        "long_spear",
        ShapeKind::Box,
        BoneTag::Weapon,
        [-0.75, 0.62, 0.30],
        [1.10, 0.08, 0.08],
        "horn",
        false,
    ));
    let armed_mesh = build_monster_mesh(&armed).expect("mesh");
    let armed_rig = build_rig(armed.archetype, &armed_mesh);
    let (armed_framing, armed_rendered) = render_all_frames(&armed_mesh, &armed_rig, &preset);

    let mut per_dir_anchor = BTreeMap::new();
    for frame in &armed_rendered {
        let prev = per_dir_anchor
            .entry(frame.direction.name.clone())
            .or_insert(frame.ground_shadow);
        assert_eq!(
            *prev, frame.ground_shadow,
            "shadow anchor drifted on direction {} at {:?} frame {}",
            frame.direction.name, frame.animation, frame.frame_index
        );
    }
    let front_armed = per_dir_anchor.get("front").expect("front anchor");
    assert!(
        (front_armed.cx - armed_framing.pivot_px[0] as f32).abs() < 0.5,
        "asymmetric weapon shifted front ground shadow cx={} away from pivot_x={}",
        front_armed.cx,
        armed_framing.pivot_px[0]
    );

    // 2. Flying creature with wide flapping wings: shadow stays constant across all wing poses,
    // ignores wing span, and leaves a clear vertical hover gap below the flying sprite.
    let mut palette_groups = BTreeMap::new();
    palette_groups.insert("fur".to_string(), "#4b3869".to_string());
    palette_groups.insert("wing".to_string(), "#7a5195".to_string());
    let flying_spec = MonsterSpec {
        schema_version: SCHEMA_VERSION,
        id: "bat_shadow_test".to_string(),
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
                [0.0, 0.44, 0.0],
                [0.32, 0.38, 0.28],
                "fur",
                false,
            ),
            make_part(
                "wing",
                ShapeKind::Prism,
                BoneTag::WingL,
                [0.52, 0.50, 0.0],
                [0.78, 0.30, 0.06],
                "wing",
                true,
            ),
        ],
    };
    let fly_mesh = build_monster_mesh(&flying_spec).expect("fly mesh");
    let fly_rig = build_rig(flying_spec.archetype, &fly_mesh);
    let (_fly_framing, fly_rendered) = render_all_frames(&fly_mesh, &fly_rig, &preset);

    let mut fly_per_dir = BTreeMap::new();
    for frame in &fly_rendered {
        let prev = fly_per_dir
            .entry(frame.direction.name.clone())
            .or_insert(frame.ground_shadow);
        assert_eq!(
            *prev, frame.ground_shadow,
            "flying shadow drifted on {} at {:?} frame {}",
            frame.direction.name, frame.animation, frame.frame_index
        );
    }

    let fly_set = process_frames(&fly_rendered, &preset);
    let shadow_px = [22, 24, 38, 255];
    let idle_front_rendered = fly_rendered
        .iter()
        .find(|f| {
            f.animation == AnimationKind::Idle && f.direction.name == "front" && f.frame_index == 0
        })
        .expect("idle front rendered");
    let idle_front_pixel = fly_set
        .frames
        .iter()
        .find(|f| {
            f.animation == AnimationKind::Idle && f.direction.name == "front" && f.frame_index == 0
        })
        .expect("idle front pixel");

    let mut sprite_max_y = 0u32;
    for y in 0..idle_front_rendered.gbuffer.height {
        for x in 0..idle_front_rendered.gbuffer.width {
            if idle_front_rendered.gbuffer.alpha
                [(y * idle_front_rendered.gbuffer.width + x) as usize]
                > 0
            {
                sprite_max_y = sprite_max_y.max(y);
            }
        }
    }
    let mut shadow_min_y = idle_front_pixel.height;
    let mut shadow_count = 0usize;
    for y in 0..idle_front_pixel.height {
        for x in 0..idle_front_pixel.width {
            if idle_front_pixel.rgba[(y * idle_front_pixel.width + x) as usize] == shadow_px {
                shadow_min_y = shadow_min_y.min(y);
                shadow_count += 1;
            }
        }
    }
    assert!(shadow_count > 0, "expected visible flying ground shadow");
    assert!(
        sprite_max_y + 2 < shadow_min_y,
        "flying creature should hover above ground shadow (sprite_max_y={sprite_max_y}, shadow_min_y={shadow_min_y})"
    );
}

#[test]
fn toon3_dither_uses_strictly_3_colors_per_material_with_ordered_checker_pattern() {
    let len = 8 * 8;
    let mut g = GBuffer {
        width: 8,
        height: 8,
        color_base: vec![[160, 90, 90]; len],
        depth: vec![1.0; len],
        // Normal right inside the shadow<->mid transition band around N.L = 0.15
        normal: vec![Vec3::new(0.58, 0.40, 0.20).normalize(); len],
        material_id: vec![1; len],
        part_id: vec![1; len],
        outline_mode: vec![OutlineMode::None; len],
        finish: vec![MaterialFinish::Matte; len],
        emissive: vec![false; len],
        alpha: vec![255; len],
    };
    let preset = RenderPreset {
        shading: ShadingMode::Toon3Dither,
        ..RenderPreset::default()
    };
    let out = shade_and_outline(&g, &preset);
    let unique: BTreeSet<[u8; 4]> = out.iter().copied().collect();
    assert!(
        unique.len() == 2,
        "expected Bayer 2x2 transition between 2 of the 3 tone colors, got {unique:?}"
    );
    assert_ne!(out[0], out[1]);
    assert_ne!(out[0], out[8]);

    // Also test crease AO lowers lighting when >= 2 neighbors are significantly closer
    g.normal = vec![Vec3::new(0.20, 0.40, 0.50).normalize(); len];
    for &(nx, ny) in &[(3usize, 4usize), (4, 3), (5, 4), (4, 5)] {
        g.depth[ny * 8 + nx] = 1.5;
    }
    let out_ao = shade_and_outline(
        &g,
        &RenderPreset {
            shading: ShadingMode::Toon3,
            ..RenderPreset::default()
        },
    );
    let center_rgb = out_ao[4 * 8 + 4];
    let corner_rgb = out_ao[0];
    assert!(
        center_rgb[0] < corner_rgb[0],
        "expected crease AO to darken recessed pixel (center={center_rgb:?}, corner={corner_rgb:?})"
    );
}

#[test]
fn protected_emissive_colors_survive_adaptive_quantization_over_63_colors() {
    let mut rgba = vec![[0, 0, 0, 0]; 16 * 16];
    for (i, slot) in rgba.iter_mut().enumerate().take(100) {
        *slot = [
            ((i * 19) % 256) as u8,
            ((i * 37) % 256) as u8,
            ((i * 61) % 256) as u8,
            255,
        ];
    }
    let eye_rgb = [255, 250, 40];
    rgba[120] = [eye_rgb[0], eye_rgb[1], eye_rgb[2], 255];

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

    let q = quantize_global_palette_with_protected(&[eye_rgb], frames, 63);
    assert!(q.quantized);
    assert!(q.palette.len() <= 64);
    assert!(
        q.palette
            .contains(&[eye_rgb[0], eye_rgb[1], eye_rgb[2], 255]),
        "protected emissive eye color must remain exact in quantized palette"
    );
}
