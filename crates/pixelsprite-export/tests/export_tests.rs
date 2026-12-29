use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use pixelsprite_core::{
    effective_hash, Archetype, BoneTag, MonsterSpec, OutlineMode, PartSpec, RenderPreset,
    ShapeKind, GENERATOR_VERSION, SCHEMA_VERSION,
};
use pixelsprite_export::{normalize_transparent_rgb, pack_and_export, verify_png_webp_parity};
use pixelsprite_mesh::build_monster_mesh;
use pixelsprite_pixel::process_frames;
use pixelsprite_render::render_all_frames;
use pixelsprite_rig::build_rig;

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_test_dir(prefix: &str) -> PathBuf {
    let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("pixelsprite_export_{prefix}_{pid}_{seq}"));
    if dir.exists() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    dir
}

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
        id: "imp_export_test".to_string(),
        archetype: Archetype::Biped,
        seed: 42,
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
                [0.26, 0.64, 0.0],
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
        ],
    }
}

#[test]
fn exports_complete_atomic_bundle_with_png_webp_parity() {
    let dir = temp_test_dir("single");
    let spec = sample_biped_spec();
    let preset = RenderPreset::default();
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(spec.archetype, &mesh);
    let (framing, rendered) = render_all_frames(&mesh, &rig, &preset);
    let sprites = process_frames(&rendered, &preset);
    let hash = effective_hash(&spec, &preset, GENERATOR_VERSION).expect("hash");

    let res = pack_and_export(&spec, &preset, &framing, &sprites, &hash, 12, &dir).expect("export");
    assert!(res.validation.ok, "errors: {:?}", res.validation.errors);
    assert!(res.validation.png_webp_parity);
    assert_eq!(res.validation.frame_count, 105);
    assert_eq!(res.validation.expected_frame_count, 105);
    assert!(res.validation.palette_colors <= 64);
    assert_eq!(res.validation.empty_frames, 0);
    assert_eq!(res.validation.clipped_frames, 0);

    for f in [
        "config.json",
        "atlas.png",
        "atlas.webp",
        "metadata.json",
        "palette.png",
        "validation.json",
        "preview.html",
    ] {
        assert!(dir.join(f).is_file(), "missing output file {f}");
    }

    let meta: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("metadata.json")).expect("read"))
            .expect("json");
    assert_eq!(meta["effective_hash"], hash);
    assert_eq!(meta["asset_id"], spec.id);
    assert_eq!(meta["seed"], 42);
    assert_eq!(meta["frames"].as_array().expect("frames").len(), 105);

    let png_bytes = std::fs::read(dir.join("atlas.png")).expect("read png");
    assert!(
        png_bytes.windows(4).any(|w| w == b"PLTE"),
        "expected atlas.png to use Indexed PLTE chunk"
    );
    let preview_html = std::fs::read_to_string(dir.join("preview.html")).expect("read preview");
    assert!(preview_html.contains("data:image/png;base64,"));
    assert_eq!(res.validation.disconnected_frames, 0);
    let anims = meta["animations"].as_array().expect("animations");
    assert_eq!(anims.len(), 6);
    for anim in anims {
        let count = anim["frame_count"].as_u64().expect("frame_count") as usize;
        let durations = anim["frame_durations_ms"]
            .as_array()
            .expect("frame_durations_ms");
        assert_eq!(durations.len(), count);
    }

    let png_bytes = std::fs::read(dir.join("atlas.png")).expect("read png");
    let webp_bytes = std::fs::read(dir.join("atlas.webp")).expect("read webp");
    assert!(verify_png_webp_parity(&png_bytes, &webp_bytes).expect("parity"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn overwrites_existing_output_dir_atomically_on_windows() {
    let dir = temp_test_dir("overwrite");
    std::fs::create_dir_all(&dir).expect("create existing dir");
    std::fs::write(dir.join("stale_file.txt"), b"should be replaced").expect("write stale");

    let spec = sample_biped_spec();
    let preset = RenderPreset::default();
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(spec.archetype, &mesh);
    let (framing, rendered) = render_all_frames(&mesh, &rig, &preset);
    let sprites = process_frames(&rendered, &preset);
    let hash = effective_hash(&spec, &preset, GENERATOR_VERSION).expect("hash");

    let res = pack_and_export(&spec, &preset, &framing, &sprites, &hash, 8, &dir).expect("export");
    assert!(res.validation.ok);
    assert!(!dir.join("stale_file.txt").exists());
    assert!(dir.join("metadata.json").is_file());

    // Overwrite a second time cleanly without leaving .tmp_ or .bak_ siblings
    let res2 =
        pack_and_export(&spec, &preset, &framing, &sprites, &hash, 9, &dir).expect("export 2");
    assert!(res2.validation.ok);

    let parent = dir.parent().expect("parent");
    let name = dir.file_name().and_then(|n| n.to_str()).expect("dir name");
    for entry in std::fs::read_dir(parent).expect("read parent") {
        let fname = entry
            .expect("entry")
            .file_name()
            .to_string_lossy()
            .to_string();
        assert!(
            !fname.starts_with(&format!(".tmp_{name}_"))
                && !fname.starts_with(&format!(".bak_{name}_")),
            "leftover staging directory: {fname}"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn paginates_atlas_when_max_atlas_dim_is_exceeded() {
    let dir = temp_test_dir("multipage");
    let spec = sample_biped_spec();
    let preset = RenderPreset {
        max_atlas_dim: 256,
        ..RenderPreset::default()
    };
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(spec.archetype, &mesh);
    let (framing, rendered) = render_all_frames(&mesh, &rig, &preset);
    let sprites = process_frames(&rendered, &preset);
    let hash = effective_hash(&spec, &preset, GENERATOR_VERSION).expect("hash");

    let res = pack_and_export(&spec, &preset, &framing, &sprites, &hash, 5, &dir).expect("export");
    assert!(res.validation.ok, "errors: {:?}", res.validation.errors);
    for page in 0..7 {
        assert!(dir.join(format!("atlas_{page}.png")).is_file());
        assert!(dir.join(format!("atlas_{page}.webp")).is_file());
    }
    assert!(!dir.join("atlas.png").exists());

    let meta: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("metadata.json")).expect("read"))
            .expect("json");
    assert_eq!(meta["atlas_pages"].as_array().expect("pages").len(), 7);

    let html = std::fs::read_to_string(dir.join("preview.html")).expect("read preview.html");
    assert!(html.contains("atlas_0.png"));
    assert!(html.contains("atlas_pages") || html.contains("atlasPages"));
    assert!(!html.contains("\"atlas.png\""));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clipped_frames_honors_margin_ge_2_for_post_outline_borders() {
    let dir_m1 = temp_test_dir("margin1");
    let dir_m2 = temp_test_dir("margin2");
    let spec = sample_biped_spec();
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(spec.archetype, &mesh);

    let preset_m1 = RenderPreset {
        margin_bottom_px: 1,
        margin_top_px: 1,
        margin_side_px: 1,
        ..RenderPreset::default()
    };
    let (framing1, rendered1) = render_all_frames(&mesh, &rig, &preset_m1);
    let sprites1 = process_frames(&rendered1, &preset_m1);
    let hash1 = effective_hash(&spec, &preset_m1, GENERATOR_VERSION).expect("hash");
    let res1 = pack_and_export(&spec, &preset_m1, &framing1, &sprites1, &hash1, 1, &dir_m1)
        .expect("export m1");
    assert_eq!(res1.validation.clipped_frames, 0);
    assert!(res1.validation.ok);

    let preset_m2 = RenderPreset {
        margin_bottom_px: 2,
        margin_top_px: 2,
        margin_side_px: 2,
        ..RenderPreset::default()
    };
    let (framing2, rendered2) = render_all_frames(&mesh, &rig, &preset_m2);
    let sprites2 = process_frames(&rendered2, &preset_m2);
    let hash2 = effective_hash(&spec, &preset_m2, GENERATOR_VERSION).expect("hash");
    let res2 = pack_and_export(&spec, &preset_m2, &framing2, &sprites2, &hash2, 1, &dir_m2)
        .expect("export m2");
    assert_eq!(res2.validation.clipped_frames, 0);
    assert!(res2.validation.ok);

    let mut px = [[10, 20, 30, 0], [40, 50, 60, 255]];
    normalize_transparent_rgb(&mut px);
    assert_eq!(px[0], [0, 0, 0, 0]);
    assert_eq!(px[1], [40, 50, 60, 255]);

    // Direct synthetic check: an opaque pixel at x=0 (1px silhouette outline on outer border)
    // is valid when margin == 1, and flagged as clipped when margin == 2.
    let mut border_m1 = sprites1;
    border_m1.frames[0].rgba[0] = [24, 20, 32, 255];
    let dir_synth_m1 = temp_test_dir("synth_m1");
    let res_synth_m1 = pack_and_export(
        &spec,
        &preset_m1,
        &framing1,
        &border_m1,
        &hash1,
        1,
        &dir_synth_m1,
    )
    .expect("export synth m1");
    assert_eq!(res_synth_m1.validation.clipped_frames, 0);
    assert!(res_synth_m1.validation.ok);

    let mut border_m2 = sprites2;
    border_m2.frames[0].rgba[0] = [24, 20, 32, 255];
    let dir_synth_m2 = temp_test_dir("synth_m2");
    let res_synth_m2 = pack_and_export(
        &spec,
        &preset_m2,
        &framing2,
        &border_m2,
        &hash2,
        1,
        &dir_synth_m2,
    )
    .expect("export synth m2");
    assert_eq!(res_synth_m2.validation.clipped_frames, 1);
    assert!(!res_synth_m2.validation.ok);
    assert!(
        !dir_synth_m2.exists(),
        "failed validation must not publish output directory"
    );

    let _ = std::fs::remove_dir_all(&dir_m1);
    let _ = std::fs::remove_dir_all(&dir_m2);
    let _ = std::fs::remove_dir_all(&dir_synth_m1);
    let _ = std::fs::remove_dir_all(&dir_synth_m2);
}

#[test]
fn failed_validation_preserves_existing_valid_bundle_and_preview_is_timing_independent() {
    let dir = temp_test_dir("gate_and_det");
    let dir_other_timing = temp_test_dir("gate_and_det_2");
    let spec = sample_biped_spec();
    let preset = RenderPreset::default();
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(spec.archetype, &mesh);
    let (framing, rendered) = render_all_frames(&mesh, &rig, &preset);
    let sprites = process_frames(&rendered, &preset);
    let hash = effective_hash(&spec, &preset, GENERATOR_VERSION).expect("hash");

    let ok1 = pack_and_export(&spec, &preset, &framing, &sprites, &hash, 7, &dir).expect("ok1");
    assert!(ok1.validation.ok);
    let ok2 = pack_and_export(
        &spec,
        &preset,
        &framing,
        &sprites,
        &hash,
        987,
        &dir_other_timing,
    )
    .expect("ok2");
    assert!(ok2.validation.ok);

    // Deterministic artifacts (including preview.html and metadata.json) ignore duration_ms.
    for file in [
        "atlas.png",
        "atlas.webp",
        "palette.png",
        "config.json",
        "metadata.json",
        "preview.html",
    ] {
        assert_eq!(
            std::fs::read(dir.join(file)).expect("read 1"),
            std::fs::read(dir_other_timing.join(file)).expect("read 2"),
            "{file} should be bit-for-bit identical across different duration_ms"
        );
    }

    let orig_atlas = std::fs::read(dir.join("atlas.png")).expect("orig atlas");
    let orig_meta = std::fs::read(dir.join("metadata.json")).expect("orig meta");

    // Attempt to export an invalid (clipped) bundle to the same existing directory.
    let mut bad_sprites = sprites;
    bad_sprites.frames[0].rgba[0] = [24, 20, 32, 255];
    let bad_res =
        pack_and_export(&spec, &preset, &framing, &bad_sprites, &hash, 11, &dir).expect("bad");
    assert!(!bad_res.validation.ok);
    assert_eq!(
        std::fs::read(dir.join("atlas.png")).expect("after atlas"),
        orig_atlas,
        "failed export must not overwrite existing atlas.png"
    );
    assert_eq!(
        std::fs::read(dir.join("metadata.json")).expect("after meta"),
        orig_meta,
        "failed export must not overwrite existing metadata.json"
    );

    // Detached floating island (>= 4 px) must trigger disconnected_frames & connectivity_warning.
    let mut detached = bad_sprites;
    detached.frames[0].rgba[0] = [0, 0, 0, 0];
    let w = preset.sprite_size as usize;
    for dy in 0..3 {
        for dx in 0..3 {
            detached.frames[0].rgba[(2 + dy) * w + (2 + dx)] = [240, 200, 80, 255];
        }
    }
    let dir_det = temp_test_dir("detached_check");
    let det_res = pack_and_export(&spec, &preset, &framing, &detached, &hash, 10, &dir_det)
        .expect("detached export");
    assert!(det_res.validation.ok);
    assert!(det_res.validation.disconnected_frames >= 1);
    assert!(det_res.validation.connectivity_warning.is_some());
    let _ = std::fs::remove_dir_all(&dir_det);

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir_other_timing);
}
