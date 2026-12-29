use pixelsprite_vfx::dotize::{clean_cell, lint_cell, oklab_to_rgb, rgb_to_oklab};
use pixelsprite_vfx::{build_preset_vfx, render_and_export_vfx, VfxOverrides};
use std::fs;

#[test]
fn oklab_roundtrip_preserves_colors() {
    for rgb in [
        [255, 0, 0],
        [45, 160, 230],
        [245, 225, 140],
        [25, 20, 32],
        [255, 255, 255],
    ] {
        let lab = rgb_to_oklab(rgb[0], rgb[1], rgb[2]);
        let back = oklab_to_rgb(lab);
        for i in 0..3 {
            let diff = (rgb[i] as i32 - back[i] as i32).abs();
            assert!(diff <= 2, "rgb={rgb:?} back={back:?}");
        }
    }
}

#[test]
fn clean_cell_removes_stray_dots_and_crumbs() {
    let w = 8;
    let mut grid = vec![-1i16; w * w];
    // Single isolated dot (crumb of 1).
    grid[w + 1] = 0;
    // Diagonal-only pair (crumbs of 1 each).
    grid[w + 5] = 1;
    grid[2 * w + 6] = 1;
    // Valid 2x2 mass.
    grid[4 * w + 3] = 2;
    grid[4 * w + 4] = 2;
    grid[5 * w + 3] = 2;
    grid[5 * w + 4] = 2;

    let _ = clean_cell(&mut grid, w, 3, 3);
    let (stray, crumbs, _edge, dots) = lint_cell(&grid, w, 3);
    assert_eq!(stray, 0);
    assert_eq!(crumbs, 0);
    assert_eq!(dots, 4);
}

#[test]
fn all_eight_presets_bake_without_empty_frames_and_export_bundle() {
    let presets = [
        "slash_arc",
        "flame_breath",
        "ice_spikes",
        "thunder_thrust",
        "nature_bloom",
        "earth_slam",
        "poison_orb",
        "arcane_ring",
    ];

    let root = std::env::temp_dir().join(format!("pixelsprite_vfx_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);

    for name in presets {
        let overrides = VfxOverrides {
            cell: Some(64),
            frames: Some(4),
            ..Default::default()
        };
        let spec = build_preset_vfx(name, name, &overrides).expect("build preset");
        let out_dir = root.join(name);
        let res = render_and_export_vfx(&spec, None, &out_dir).expect("export vfx");
        assert!(res.validation.ok, "{name} failed: {:?}", res.validation);
        assert_eq!(res.validation.empty_frames, 0, "{name} had empty frames");
        assert!(out_dir.join("atlas.png").is_file());
        assert!(out_dir.join("review.png").is_file());
        assert!(out_dir.join("metadata.json").is_file());
        assert!(out_dir.join("validation.json").is_file());
        assert!(out_dir.join("preview.html").is_file());
        if spec.split.is_some() {
            assert!(out_dir.join("atlas_front.png").is_file(), "{name} front");
            assert!(out_dir.join("atlas_back.png").is_file(), "{name} back");
        }
    }

    let _ = fs::remove_dir_all(&root);
}
