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

    assert_eq!(
        fs::read(out1.join("atlas.png")).expect("read atlas1.png"),
        fs::read(out2.join("atlas.png")).expect("read atlas2.png")
    );
    assert_eq!(
        fs::read(out1.join("atlas.webp")).expect("read atlas1.webp"),
        fs::read(out2.join("atlas.webp")).expect("read atlas2.webp")
    );
    assert_eq!(
        fs::read(out1.join("metadata.json")).expect("read metadata1.json"),
        fs::read(out2.join("metadata.json")).expect("read metadata2.json")
    );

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
