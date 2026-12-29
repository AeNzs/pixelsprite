use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use pixelsprite_core::{validate_spec, MonsterSpec};

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_test_dir(label: &str) -> PathBuf {
    let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("pixelsprite_cli_test_{label}_{pid}_{seq}"));
    if dir.exists() {
        let _ = fs::remove_dir_all(&dir);
    }
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn workspace_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

fn bin_path() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_pixelsprite"))
}

fn run_cli_raw(args: &[&str]) -> Output {
    Command::new(bin_path())
        .args(args)
        .current_dir(workspace_root())
        .output()
        .expect("run pixelsprite binary")
}

fn run_cli(args: &[&str]) -> String {
    let out = run_cli_raw(args);
    assert!(
        out.status.success(),
        "command {:?} failed (status={:?}):\nstdout:\n{}\nstderr:\n{}",
        args,
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn path_str(p: &Path) -> &str {
    p.to_str().expect("utf8 path")
}

#[test]
fn cli_render_is_deterministic_bit_for_bit() {
    let out1 = temp_test_dir("cli_det_1");
    let out2 = temp_test_dir("cli_det_2");

    run_cli(&[
        "render",
        "examples/monsters/imp_biped.json",
        "--out",
        path_str(&out1),
    ]);
    run_cli(&[
        "render",
        "examples/monsters/imp_biped.json",
        "--out",
        path_str(&out2),
    ]);

    for file in [
        "atlas.png",
        "atlas.webp",
        "palette.png",
        "config.json",
        "metadata.json",
        "preview.html",
    ] {
        assert_eq!(
            fs::read(out1.join(file)).expect("read file 1"),
            fs::read(out2.join(file)).expect("read file 2"),
            "{file} differed across deterministic render runs"
        );
    }

    let _ = fs::remove_dir_all(&out1);
    let _ = fs::remove_dir_all(&out2);
}

#[test]
fn cli_render_all_four_examples_pass_validation_and_framing() {
    let root = temp_test_dir("all_examples");
    for name in ["imp_biped", "wolf_quadruped", "bat_flying", "slime_blob"] {
        let spec_path = format!("examples/monsters/{name}.json");
        let out_dir = root.join(name);
        run_cli(&["render", &spec_path, "--out", path_str(&out_dir)]);

        let val: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(out_dir.join("validation.json")).expect("read validation"),
        )
        .expect("parse validation");

        assert_eq!(val["ok"], true, "{name} validation not ok: {val}");
        assert_eq!(val["frame_count"], 105, "{name} frame_count");
        assert_eq!(val["png_webp_parity"], true, "{name} parity");
        assert_eq!(val["empty_frames"], 0, "{name} empty_frames");
        assert_eq!(val["clipped_frames"], 0, "{name} clipped_frames");
        assert!(
            val["palette_colors"].as_u64().expect("palette") <= 64,
            "{name} palette > 64"
        );
        assert!(
            val["framing_warning"].is_null(),
            "{name} triggered framing_warning: {}",
            val["framing_warning"]
        );
        let ratio = val["idle_height_ratio"]
            .as_f64()
            .expect("idle_height_ratio");
        assert!(ratio >= 0.45, "{name} idle_height_ratio={ratio} < 0.45");
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cli_render_supports_size_directions_outline_and_seed_flags() {
    let root = temp_test_dir("flags");

    // 32px + 8 directions + ink outline
    let out_32 = root.join("out_32_8dir_ink");
    run_cli(&[
        "render",
        "examples/monsters/imp_biped.json",
        "--out",
        path_str(&out_32),
        "--size",
        "32",
        "--directions",
        "8",
        "--outline",
        "ink",
    ]);
    let meta_32: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out_32.join("metadata.json")).expect("meta32"))
            .expect("json");
    assert_eq!(meta_32["sprite_size"]["w"], 32);
    assert_eq!(meta_32["sprite_size"]["h"], 32);
    assert_eq!(meta_32["directions"].as_array().expect("dirs").len(), 8);
    assert_eq!(meta_32["frames"].as_array().expect("frames").len(), 168);
    let cfg_32: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out_32.join("config.json")).expect("cfg32"))
            .expect("json");
    assert_eq!(cfg_32["preset"]["outline_style"], "single_dark_ink");

    // 128px + 5 directions + tinted outline + --seed + --vary-seed
    let out_128_base = root.join("out_128_base");
    run_cli(&[
        "render",
        "examples/monsters/slime_blob.json",
        "--out",
        path_str(&out_128_base),
        "--size",
        "128",
        "--directions",
        "5",
        "--outline",
        "tinted",
        "--seed",
        "777",
    ]);
    let out_128_varied = root.join("out_128_varied");
    run_cli(&[
        "render",
        "examples/monsters/slime_blob.json",
        "--out",
        path_str(&out_128_varied),
        "--size",
        "128",
        "--directions",
        "5",
        "--outline",
        "tinted",
        "--seed",
        "777",
        "--vary-seed",
    ]);

    let meta_base: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(out_128_base.join("metadata.json")).expect("meta base"),
    )
    .expect("json");
    let meta_varied: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(out_128_varied.join("metadata.json")).expect("meta varied"),
    )
    .expect("json");
    assert_eq!(meta_base["sprite_size"]["w"], 128);
    assert_eq!(meta_base["seed"], 777);
    assert_eq!(meta_varied["seed"], 777);
    assert_ne!(meta_base["effective_hash"], meta_varied["effective_hash"]);

    let cfg_base: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(out_128_base.join("config.json")).expect("cfg base"),
    )
    .expect("json");
    let cfg_varied: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(out_128_varied.join("config.json")).expect("cfg varied"),
    )
    .expect("json");
    assert_eq!(cfg_base["preset"]["outline_style"], "tinted_dark");
    assert_ne!(
        cfg_base["spec"]["palette_groups"],
        cfg_varied["spec"]["palette_groups"]
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cli_validate_accepts_valid_and_rejects_invalid_or_traversal_specs() {
    run_cli(&["validate", "examples/monsters/wolf_quadruped.json"]);

    let tmp = temp_test_dir("validate");
    let bad_traversal = tmp.join("traversal.json");
    let mut spec: MonsterSpec = serde_json::from_str(
        &fs::read_to_string(workspace_root().join("examples/monsters/imp_biped.json"))
            .expect("read imp"),
    )
    .expect("parse imp");
    spec.id = "../evil".to_string();
    fs::write(
        &bad_traversal,
        serde_json::to_string_pretty(&spec).expect("serialize"),
    )
    .expect("write traversal");

    let out_trav = run_cli_raw(&["validate", path_str(&bad_traversal)]);
    assert!(
        !out_trav.status.success(),
        "traversal spec should fail validate"
    );

    let bad_json = tmp.join("broken.json");
    fs::write(&bad_json, "{ not valid json").expect("write broken");
    let out_json = run_cli_raw(&["validate", path_str(&bad_json)]);
    assert!(
        !out_json.status.success(),
        "broken json should fail validate"
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn cli_batch_isolates_broken_spec_and_resume_skips_completed_assets() {
    let root = temp_test_dir("batch");
    let input_dir = root.join("in");
    let out_dir = root.join("out");
    fs::create_dir_all(&input_dir).expect("create input dir");

    let templates = [
        "examples/monsters/imp_biped.json",
        "examples/monsters/wolf_quadruped.json",
        "examples/monsters/bat_flying.json",
        "examples/monsters/slime_blob.json",
    ];
    let parsed_templates: Vec<MonsterSpec> = templates
        .iter()
        .map(|rel| {
            let txt = fs::read_to_string(workspace_root().join(rel)).expect("read template");
            serde_json::from_str(&txt).expect("parse template")
        })
        .collect();

    for i in 0..20usize {
        let mut spec = parsed_templates[i % parsed_templates.len()].clone();
        spec.id = format!("mob_{i:02}");
        spec.seed = (i as u64) + 1;
        let path = input_dir.join(format!("{}.json", spec.id));
        fs::write(&path, serde_json::to_string_pretty(&spec).expect("json")).expect("write");
    }

    // 1 intentionally broken spec
    fs::write(
        input_dir.join("zzz_broken.json"),
        r#"{ "schema_version": 1, "id": "../bad", "archetype": "biped", "palette_groups": {}, "parts": [] }"#,
    )
    .expect("write broken");

    let output = run_cli_raw(&["batch", path_str(&input_dir), "--out", path_str(&out_dir)]);
    assert!(
        output.status.success(),
        "batch should exit 0 even with isolated failure:\nstderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let report: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(out_dir.join("batch_report.json")).expect("read batch_report"),
    )
    .expect("parse report");
    assert_eq!(report["total"], 21);
    assert_eq!(report["succeeded"], 20);
    assert_eq!(report["skipped"], 0);
    assert_eq!(report["failed"], 1);
    assert_eq!(report["cancelled"], false);
    assert!(out_dir.join("index.html").is_file());

    // Resume should skip all 20 valid assets and still report 1 failed
    let output2 = run_cli_raw(&[
        "batch",
        path_str(&input_dir),
        "--out",
        path_str(&out_dir),
        "--resume",
    ]);
    assert!(output2.status.success(), "resume batch should exit 0");

    let report2: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(out_dir.join("batch_report.json")).expect("read batch_report 2"),
    )
    .expect("parse report 2");
    assert_eq!(report2["total"], 21);
    assert_eq!(report2["succeeded"], 0);
    assert_eq!(report2["skipped"], 20);
    assert_eq!(report2["failed"], 1);
    assert_eq!(report2["cancelled"], false);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cli_schema_outputs_valid_json_schema_and_example() {
    let out = run_cli(&["schema"]);
    let schema: serde_json::Value = serde_json::from_str(&out).expect("valid json schema");
    assert!(schema.get("properties").is_some(), "missing properties");

    let out_ex = run_cli(&["schema", "--example"]);
    let doc: serde_json::Value = serde_json::from_str(&out_ex).expect("valid schema --example");
    assert!(doc
        .get("schema")
        .and_then(|s| s.get("properties"))
        .is_some());
    let example_val = doc.get("example").expect("example key").clone();
    let example_spec: MonsterSpec =
        serde_json::from_value(example_val).expect("example parses as MonsterSpec");
    assert!(validate_spec(&example_spec).is_ok());
}

#[test]
fn cli_batch_preflight_rejects_case_insensitive_duplicate_ids_before_output() {
    let root = temp_test_dir("dup_id");
    let input_dir = root.join("in");
    let out_dir = root.join("out_should_not_exist");
    fs::create_dir_all(&input_dir).expect("create input dir");

    let base_txt = fs::read_to_string(workspace_root().join("examples/monsters/imp_biped.json"))
        .expect("read imp");
    let mut s1: MonsterSpec = serde_json::from_str(&base_txt).expect("parse 1");
    let mut s2 = s1.clone();
    s1.id = "ImpMob".to_string();
    s2.id = "impmob".to_string();

    fs::write(
        input_dir.join("a_upper.json"),
        serde_json::to_string_pretty(&s1).expect("ser 1"),
    )
    .expect("write 1");
    fs::write(
        input_dir.join("b_lower.json"),
        serde_json::to_string_pretty(&s2).expect("ser 2"),
    )
    .expect("write 2");

    let out = run_cli_raw(&[
        "batch",
        path_str(&input_dir),
        "--out",
        path_str(&out_dir),
        "--jobs",
        "1",
    ]);
    assert!(
        !out.status.success(),
        "batch with case-insensitive duplicate ids must fail preflight"
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("duplicate asset id"),
        "unexpected stderr: {stderr}"
    );
    assert!(
        !out_dir.exists(),
        "failed preflight must not create output directory"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cli_batch_resume_rebuilds_missing_corrupted_or_stale_revision_payloads() {
    let root = temp_test_dir("resume_integrity");
    let input_dir = root.join("in");
    let out_dir = root.join("out");
    fs::create_dir_all(&input_dir).expect("create input dir");

    let spec_txt = fs::read_to_string(workspace_root().join("examples/monsters/imp_biped.json"))
        .expect("read imp");
    fs::write(input_dir.join("imp_biped.json"), &spec_txt).expect("write spec");

    run_cli(&["batch", path_str(&input_dir), "--out", path_str(&out_dir)]);
    let asset_dir = out_dir.join("imp_biped");
    let orig_webp = fs::read(asset_dir.join("atlas.webp")).expect("orig webp");

    // 1. Intact output -> skipped
    run_cli(&[
        "batch",
        path_str(&input_dir),
        "--out",
        path_str(&out_dir),
        "--resume",
    ]);
    let rep1: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out_dir.join("batch_report.json")).expect("rep1"))
            .expect("json");
    assert_eq!(rep1["skipped"], 1);
    assert_eq!(rep1["succeeded"], 0);

    // 2. Rename both atlases -> must re-render instead of skipping
    fs::rename(
        asset_dir.join("atlas.png"),
        asset_dir.join("atlas.png.moved"),
    )
    .expect("mv png");
    fs::rename(
        asset_dir.join("atlas.webp"),
        asset_dir.join("atlas.webp.moved"),
    )
    .expect("mv webp");
    run_cli(&[
        "batch",
        path_str(&input_dir),
        "--out",
        path_str(&out_dir),
        "--resume",
    ]);
    let rep2: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out_dir.join("batch_report.json")).expect("rep2"))
            .expect("json");
    assert_eq!(rep2["succeeded"], 1);
    assert_eq!(rep2["skipped"], 0);
    assert!(asset_dir.join("atlas.png").is_file());
    assert!(asset_dir.join("atlas.webp").is_file());

    // 3. Corrupt 1 byte of atlas.webp (same size) -> checksum mismatch forces rebuild
    let mut corrupted = fs::read(asset_dir.join("atlas.webp")).expect("read webp");
    corrupted[0] ^= 0xff;
    fs::write(asset_dir.join("atlas.webp"), &corrupted).expect("write corrupted");
    run_cli(&[
        "batch",
        path_str(&input_dir),
        "--out",
        path_str(&out_dir),
        "--resume",
    ]);
    let rep3: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out_dir.join("batch_report.json")).expect("rep3"))
            .expect("json");
    assert_eq!(rep3["succeeded"], 1);
    assert_eq!(rep3["skipped"], 0);
    assert_eq!(
        fs::read(asset_dir.join("atlas.webp")).expect("rebuilt webp"),
        orig_webp
    );

    // 4. Stale pipeline_rev in metadata.json -> invalidated and rebuilt
    let mut meta: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(asset_dir.join("metadata.json")).expect("read meta"),
    )
    .expect("json");
    meta["pipeline_rev"] = serde_json::json!(1);
    fs::write(
        asset_dir.join("metadata.json"),
        serde_json::to_string_pretty(&meta).expect("ser meta"),
    )
    .expect("write stale meta");
    run_cli(&[
        "batch",
        path_str(&input_dir),
        "--out",
        path_str(&out_dir),
        "--resume",
    ]);
    let rep4: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out_dir.join("batch_report.json")).expect("rep4"))
            .expect("json");
    assert_eq!(rep4["succeeded"], 1);
    assert_eq!(rep4["skipped"], 0);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cli_render_supports_shading_flag() {
    let root = temp_test_dir("shading_flag");
    let dither_dir = root.join("dither");
    let toon3_dir = root.join("toon3");
    let toon5_dir = root.join("toon5");

    run_cli(&[
        "render",
        "examples/monsters/imp_biped.json",
        "--out",
        path_str(&dither_dir),
        "--shading",
        "toon3-dither",
    ]);
    run_cli(&[
        "render",
        "examples/monsters/imp_biped.json",
        "--out",
        path_str(&toon3_dir),
        "--shading",
        "toon3",
    ]);
    run_cli(&[
        "render",
        "examples/monsters/imp_biped.json",
        "--out",
        path_str(&toon5_dir),
        "--shading",
        "toon5",
    ]);

    let png_dither = fs::read(dither_dir.join("atlas.png")).expect("dither png");
    let png_toon3 = fs::read(toon3_dir.join("atlas.png")).expect("toon3 png");
    let png_toon5 = fs::read(toon5_dir.join("atlas.png")).expect("toon5 png");
    assert_ne!(png_dither, png_toon3);
    assert_ne!(png_toon3, png_toon5);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cli_render_sidescroller_with_weapon_attachment() {
    let root = temp_test_dir("sidescroller_weapon");
    let weapon_path = root.join("test_blade.json");
    let out_dir = root.join("out");

    let weapon_json = r##"{
  "schema_version": 1,
  "id": "test_blade",
  "palette_groups": {
    "metal": "#cfd8dc",
    "grip": "#593b2a"
  },
  "material_finishes": {
    "metal": "metal"
  },
  "parts": [
    {
      "id": "grip",
      "shape": "cylinder",
      "bone": "weapon",
      "pos": [-0.32, 0.48, 0.12],
      "rot": [50.0, 0.0, 0.0],
      "size": [0.05, 0.22, 0.05],
      "mat": "grip"
    },
    {
      "id": "blade",
      "shape": "box",
      "bone": "weapon",
      "pos": [-0.32, 0.64, 0.26],
      "rot": [50.0, 0.0, 0.0],
      "size": [0.06, 0.34, 0.03],
      "mat": "metal"
    }
  ]
}"##;
    fs::write(&weapon_path, weapon_json).expect("write weapon spec");

    run_cli(&[
        "render",
        "examples/monsters/imp_biped.json",
        "--sidescroller",
        "--weapon",
        path_str(&weapon_path),
        "--out",
        path_str(&out_dir),
    ]);

    let meta: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(out_dir.join("metadata.json")).expect("read metadata"),
    )
    .expect("parse metadata");
    let dirs = meta["directions"].as_array().expect("directions array");
    assert_eq!(dirs.len(), 1);
    assert_eq!(dirs[0]["name"], "side");

    let anim_names: Vec<&str> = meta["animations"]
        .as_array()
        .expect("animations array")
        .iter()
        .map(|a| a["name"].as_str().expect("anim name"))
        .collect();
    for expected in [
        "idle",
        "walk",
        "attack",
        "hit",
        "death",
        "special",
        "jump",
        "fall",
        "dodge_roll",
        "ground_slam",
        "ledge_grab",
    ] {
        assert!(
            anim_names.contains(&expected),
            "missing animation '{expected}' in {anim_names:?}"
        );
    }
    assert_eq!(anim_names.len(), 11);
    assert_eq!(meta["asset_id"], "imp_biped_test_blade");

    let val: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(out_dir.join("validation.json")).expect("read validation"),
    )
    .expect("parse validation");
    assert_eq!(val["ok"], true, "validation not ok: {val}");
    assert_eq!(val["clipped_frames"], 0, "clipped_frames: {val}");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cli_render_rejects_bad_weapon_bone() {
    let root = temp_test_dir("bad_weapon_bone");
    let weapon_path = root.join("bad_weapon.json");
    let out_dir = root.join("out");

    let weapon_json = r##"{
  "schema_version": 1,
  "id": "bad_blade",
  "palette_groups": {
    "metal": "#cfd8dc"
  },
  "parts": [
    {
      "id": "blade",
      "shape": "box",
      "bone": "arm_r",
      "pos": [-0.32, 0.64, 0.26],
      "size": [0.06, 0.34, 0.03],
      "mat": "metal"
    }
  ]
}"##;
    fs::write(&weapon_path, weapon_json).expect("write bad weapon spec");

    let out = run_cli_raw(&[
        "render",
        "examples/monsters/imp_biped.json",
        "--weapon",
        path_str(&weapon_path),
        "--out",
        path_str(&out_dir),
    ]);
    assert!(
        !out.status.success(),
        "expected non-zero exit for non-weapon bone"
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("BoneTag::Weapon"),
        "unexpected stderr: {stderr}"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cli_batch_resume_rebuilds_when_attached_vfx_is_missing() {
    let root = temp_test_dir("resume_missing_vfx");
    let input_dir = root.join("in");
    let out_dir = root.join("out");
    fs::create_dir_all(&input_dir).expect("create input dir");

    let base_txt = fs::read_to_string(workspace_root().join("examples/monsters/imp_biped.json"))
        .expect("read imp");
    let mut spec: serde_json::Value = serde_json::from_str(&base_txt).expect("parse imp json");
    spec["effects"] = serde_json::json!([
        {
            "id": "test_slash",
            "trigger": "attack",
            "preset": "slash_arc",
            "cell": 128,
            "frames": 8,
            "fps": 18,
            "split": 0.85
        }
    ]);
    fs::write(
        input_dir.join("imp_biped.json"),
        serde_json::to_string_pretty(&spec).expect("ser spec"),
    )
    .expect("write spec");

    run_cli(&["batch", path_str(&input_dir), "--out", path_str(&out_dir)]);
    let rep0: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out_dir.join("batch_report.json")).expect("rep0"))
            .expect("json");
    assert_eq!(rep0["succeeded"], 1, "initial batch failed: {rep0}");
    let vfx_atlas = out_dir.join("imp_biped/vfx/test_slash/atlas.png");
    assert!(vfx_atlas.is_file(), "expected attached vfx atlas.png");

    // 1. Intact output + VFX -> skipped
    run_cli(&[
        "batch",
        path_str(&input_dir),
        "--out",
        path_str(&out_dir),
        "--resume",
    ]);
    let rep1: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out_dir.join("batch_report.json")).expect("rep1"))
            .expect("json");
    assert_eq!(rep1["skipped"], 1, "expected skip on intact vfx: {rep1}");
    assert_eq!(rep1["succeeded"], 0);

    // 2. Remove attached VFX atlas -> must rebuild
    fs::remove_file(&vfx_atlas).expect("remove vfx atlas");
    run_cli(&[
        "batch",
        path_str(&input_dir),
        "--out",
        path_str(&out_dir),
        "--resume",
    ]);
    let rep2: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out_dir.join("batch_report.json")).expect("rep2"))
            .expect("json");
    assert_eq!(
        rep2["succeeded"], 1,
        "expected rebuild on missing vfx: {rep2}"
    );
    assert_eq!(rep2["skipped"], 0);
    assert!(vfx_atlas.is_file(), "expected rebuilt vfx atlas.png");

    let _ = fs::remove_dir_all(&root);
}
