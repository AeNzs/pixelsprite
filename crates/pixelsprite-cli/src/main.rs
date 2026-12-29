mod batch;
mod dynamic_gallery;
mod gallery;
mod pipeline;
mod serve;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use pixelsprite_core::{
    merge_weapon_attachment, Archetype, BoneTag, MonsterSpec, OutlineMode, PartSpec, ShapeKind,
    SCHEMA_VERSION,
};
use serde::Serialize;

use crate::batch::{run_batch, BatchStatus};
use crate::pipeline::{
    apply_spec_overrides, build_effective_preset, load_preset, load_spec, load_weapon_spec,
    render_single_spec, OutlineArg, PresetOverrides, ShadingArg,
};
use crate::serve::run_serve;

#[derive(Debug, Parser)]
#[command(
    name = "pixelsprite",
    version,
    about = "Deterministic pure-Rust 3D-to-pixel-art monster spritesheet generator"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Render a single monster JSON blueprint into a sprite bundle
    Render {
        /// Path to monster spec JSON file
        spec: PathBuf,
        /// Output bundle directory
        #[arg(long)]
        out: PathBuf,
        /// Optional render preset JSON file
        #[arg(long)]
        preset: Option<PathBuf>,
        /// Use side-scroller base preset (1 side direction, 11 animations) when --preset is omitted
        #[arg(long)]
        sidescroller: bool,
        /// Optional WeaponAttachmentSpec JSON file to merge onto the weapon bone
        #[arg(long)]
        weapon: Option<PathBuf>,
        /// Sprite cell size in pixels (32, 64, 128, or 256)
        #[arg(long)]
        size: Option<u32>,
        /// Number of camera directions (1, 5, or 8)
        #[arg(long)]
        directions: Option<u32>,
        /// Outline color style (tinted or ink)
        #[arg(long, value_enum)]
        outline: Option<OutlineArg>,
        /// Shading mode (toon3-dither, toon3, or toon5)
        #[arg(long, value_enum)]
        shading: Option<ShadingArg>,
        /// Enable deterministic palette variation from seed
        #[arg(long)]
        vary_seed: bool,
        /// Override spec seed
        #[arg(long)]
        seed: Option<u64>,
    },
    /// Render a directory of *.json monster blueprints in parallel
    Batch {
        /// Input directory containing *.json monster specs
        input_dir: PathBuf,
        /// Output root directory
        #[arg(long)]
        out: PathBuf,
        /// Optional render preset JSON file
        #[arg(long)]
        preset: Option<PathBuf>,
        /// Use side-scroller base preset (1 side direction, 11 animations) when --preset is omitted
        #[arg(long)]
        sidescroller: bool,
        /// Sprite cell size in pixels (32, 64, 128, or 256)
        #[arg(long)]
        size: Option<u32>,
        /// Number of camera directions (1, 5, or 8)
        #[arg(long)]
        directions: Option<u32>,
        /// Outline color style (tinted or ink)
        #[arg(long, value_enum)]
        outline: Option<OutlineArg>,
        /// Shading mode (toon3-dither, toon3, or toon5)
        #[arg(long, value_enum)]
        shading: Option<ShadingArg>,
        /// Enable deterministic palette variation from seed
        #[arg(long)]
        vary_seed: bool,
        /// Skip valid monsters whose effective_hash already matches
        #[arg(long)]
        resume: bool,
        /// Worker thread count (defaults to rayon global default)
        #[arg(long)]
        jobs: Option<usize>,
    },
    /// Watch a monster JSON spec (and optional preset) and re-render on change
    Watch {
        /// Path to monster spec JSON file
        spec: PathBuf,
        /// Output bundle directory
        #[arg(long)]
        out: PathBuf,
        /// Optional render preset JSON file
        #[arg(long)]
        preset: Option<PathBuf>,
        /// Use side-scroller base preset (1 side direction, 11 animations) when --preset is omitted
        #[arg(long)]
        sidescroller: bool,
        /// Optional WeaponAttachmentSpec JSON file to merge onto the weapon bone
        #[arg(long)]
        weapon: Option<PathBuf>,
        /// Sprite cell size in pixels (32, 64, 128, or 256)
        #[arg(long)]
        size: Option<u32>,
        /// Number of camera directions (1, 5, or 8)
        #[arg(long)]
        directions: Option<u32>,
        /// Outline color style (tinted or ink)
        #[arg(long, value_enum)]
        outline: Option<OutlineArg>,
        /// Shading mode (toon3-dither, toon3, or toon5)
        #[arg(long, value_enum)]
        shading: Option<ShadingArg>,
        /// Enable deterministic palette variation from seed
        #[arg(long)]
        vary_seed: bool,
        /// Override spec seed
        #[arg(long)]
        seed: Option<u64>,
        /// Polling interval in milliseconds
        #[arg(long, default_value_t = 350)]
        interval_ms: u64,
    },
    /// Serve an output gallery directory over local HTTP
    Serve {
        /// Directory containing rendered index.html / preview.html
        dir: PathBuf,
        /// Local HTTP port
        #[arg(long, default_value_t = 8080)]
        port: u16,
    },
    /// Write the universal zero-update dynamic Bestiarium HTML gallery
    Gallery {
        /// Output HTML path (e.g. output/index.html)
        #[arg(long)]
        out: PathBuf,
    },
    /// Render a single 8-way procedural VFX JSON blueprint
    Vfx {
        /// Path to VFX spec JSON file
        spec: PathBuf,
        /// Output bundle directory
        #[arg(long)]
        out: PathBuf,
        /// Override cell size in pixels (32, 64, 128, or 256)
        #[arg(long)]
        size: Option<u32>,
        /// Override direction count (5 or 8)
        #[arg(long)]
        directions: Option<u32>,
    },
    /// Render a directory of *.json VFX blueprints in parallel
    VfxBatch {
        /// Input directory containing *.json VFX specs
        input_dir: PathBuf,
        /// Output root directory
        #[arg(long)]
        out: PathBuf,
        /// Override cell size in pixels (32, 64, 128, or 256)
        #[arg(long)]
        size: Option<u32>,
        /// Override direction count (5 or 8)
        #[arg(long)]
        directions: Option<u32>,
    },
    /// Render a built-in 8-way VFX preset directly without writing JSON
    VfxPreset {
        /// Preset name (slash_arc, flame_breath, ice_spikes, thunder_thrust, nature_bloom, earth_slam, poison_orb, arcane_ring)
        preset: String,
        /// Output bundle directory
        #[arg(long)]
        out: PathBuf,
        /// Custom asset id (defaults to preset name)
        #[arg(long)]
        id: Option<String>,
        /// Override cell size in pixels (32, 64, 128, or 256)
        #[arg(long)]
        size: Option<u32>,
        /// Override direction count (5 or 8)
        #[arg(long)]
        directions: Option<u32>,
        /// Optional front/back depth split axis height
        #[arg(long)]
        split: Option<f32>,
        /// Optional 4-color comma-separated hex ramp (e.g. "#220011,#aa1122,#ff7722,#fff2bb")
        #[arg(long)]
        palette: Option<String>,
    },
    /// Render a single platformer world set (16:9 parallax, tileset, 3D buildings)
    World {
        /// Path to WorldSpec JSON file
        spec: PathBuf,
        /// Output world bundle directory
        #[arg(long)]
        out: PathBuf,
    },
    /// Validate a monster JSON blueprint without rendering
    Validate {
        /// Path to monster spec JSON file
        spec: PathBuf,
    },
    /// Print the JSON Schema for MonsterSpec (optionally with a compact example)
    Schema {
        /// Include a compact MonsterSpec example alongside the schema
        #[arg(long)]
        example: bool,
    },
}

#[derive(Serialize)]
struct SchemaWithExample {
    schema: schemars::schema::RootSchema,
    example: MonsterSpec,
}

fn compact_example_spec() -> MonsterSpec {
    let mut palette_groups = BTreeMap::new();
    palette_groups.insert("skin".to_string(), "#8a3b4f".to_string());
    palette_groups.insert("eye".to_string(), "#ffe066".to_string());
    palette_groups.insert("horn".to_string(), "#e5d5b5".to_string());

    MonsterSpec {
        schema_version: SCHEMA_VERSION,
        id: "imp_example".to_string(),
        archetype: Archetype::Biped,
        seed: 42,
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
                size: [0.46, 0.50, 0.34],
                mat: "skin".to_string(),
                mirror_x: false,
                outline: OutlineMode::Full,
                pivot_override: None,
                emissive: false,
                taper: [1.0, 1.0],
                bend: 0.0,
            },
            PartSpec {
                id: "head".to_string(),
                shape: ShapeKind::Sphere,
                bone: BoneTag::Head,
                pos: [0.0, 0.96, 0.02],
                rot: [0.0, 0.0, 0.0],
                size: [0.40, 0.36, 0.36],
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
                pos: [0.10, 1.00, 0.18],
                rot: [0.0, 0.0, 0.0],
                size: [0.08, 0.09, 0.06],
                mat: "eye".to_string(),
                mirror_x: true,
                outline: OutlineMode::None,
                pivot_override: None,
                emissive: false,
                taper: [1.0, 1.0],
                bend: 0.0,
            },
            PartSpec {
                id: "horn".to_string(),
                shape: ShapeKind::Cone,
                bone: BoneTag::Horn,
                pos: [0.13, 1.22, 0.0],
                rot: [0.0, 0.0, -24.0],
                size: [0.10, 0.22, 0.10],
                mat: "horn".to_string(),
                mirror_x: true,
                outline: OutlineMode::Full,
                pivot_override: None,
                emissive: false,
                taper: [1.0, 1.0],
                bend: 0.0,
            },
            PartSpec {
                id: "leg".to_string(),
                shape: ShapeKind::Capsule,
                bone: BoneTag::LegL,
                pos: [0.14, 0.19, 0.0],
                rot: [0.0, 0.0, 0.0],
                size: [0.15, 0.36, 0.15],
                mat: "skin".to_string(),
                mirror_x: true,
                outline: OutlineMode::Full,
                pivot_override: None,
                emissive: false,
                taper: [1.0, 1.0],
                bend: 0.0,
            },
        ],
    }
}

fn file_stamp(path: &Path) -> Option<(u64, SystemTime)> {
    let meta = fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    Some((meta.len(), modified))
}

fn render_once_from_paths(
    spec_path: &Path,
    preset_path: Option<&Path>,
    sidescroller: bool,
    weapon_path: Option<&Path>,
    overrides: &PresetOverrides,
    out: &Path,
) -> Result<()> {
    let loaded_spec = load_spec(spec_path)?;
    let loaded_spec = match weapon_path {
        Some(wp) => {
            let weapon_spec = load_weapon_spec(wp)?;
            merge_weapon_attachment(&loaded_spec, &weapon_spec)
                .with_context(|| format!("failed to merge weapon '{}'", wp.display()))?
        }
        None => loaded_spec,
    };
    let base_preset = load_preset(preset_path, sidescroller)?;
    let effective_preset = build_effective_preset(&base_preset, overrides)?;
    let effective_spec = apply_spec_overrides(&loaded_spec, overrides);
    let result = render_single_spec(&effective_spec, &effective_preset, out)?;
    println!(
        "rendered '{}' -> {} ({} frames, {} colors, png={} B, webp={} B, {} ms)",
        effective_spec.id,
        result.output_dir.display(),
        result.validation.frame_count,
        result.validation.palette_colors,
        result.validation.png_bytes,
        result.validation.webp_bytes,
        result.validation.duration_ms
    );
    if let Some(warning) = &result.validation.framing_warning {
        eprintln!("warning: {warning}");
    }
    Ok(())
}

fn run() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Render {
            spec,
            out,
            preset,
            sidescroller,
            weapon,
            size,
            directions,
            outline,
            shading,
            vary_seed,
            seed,
        } => {
            let overrides = PresetOverrides {
                size,
                directions,
                outline,
                shading,
                vary_seed,
                seed,
            };
            render_once_from_paths(
                &spec,
                preset.as_deref(),
                sidescroller,
                weapon.as_deref(),
                &overrides,
                &out,
            )?;
        }
        Commands::Batch {
            input_dir,
            out,
            preset,
            sidescroller,
            size,
            directions,
            outline,
            shading,
            vary_seed,
            resume,
            jobs,
        } => {
            let base_preset = load_preset(preset.as_deref(), sidescroller)?;
            let overrides = PresetOverrides {
                size,
                directions,
                outline,
                shading,
                vary_seed,
                seed: None,
            };
            let effective_preset = build_effective_preset(&base_preset, &overrides)?;
            let report = run_batch(&input_dir, &out, &effective_preset, resume, jobs)?;
            println!(
                "batch complete: total={}, succeeded={}, skipped={}, failed={}, duration={} ms",
                report.total,
                report.succeeded,
                report.skipped,
                report.failed,
                report.total_duration_ms
            );
            for entry in report
                .entries
                .iter()
                .filter(|e| e.status == BatchStatus::Failed)
            {
                let msg = entry.error.as_deref().unwrap_or("unknown error");
                eprintln!("failed [{}] ({}): {}", entry.id, entry.file, msg);
            }
        }
        Commands::Watch {
            spec,
            out,
            preset,
            sidescroller,
            weapon,
            size,
            directions,
            outline,
            shading,
            vary_seed,
            seed,
            interval_ms,
        } => {
            let overrides = PresetOverrides {
                size,
                directions,
                outline,
                shading,
                vary_seed,
                seed,
            };
            let stop = Arc::new(AtomicBool::new(false));
            let stop_handler = Arc::clone(&stop);
            ctrlc::set_handler(move || {
                stop_handler.store(true, Ordering::SeqCst);
            })
            .context("failed to install Ctrl+C handler")?;

            let mut last_spec_stamp = file_stamp(&spec);
            let mut last_preset_stamp = preset.as_deref().and_then(file_stamp);
            let mut last_weapon_stamp = weapon.as_deref().and_then(file_stamp);
            if let Err(err) = render_once_from_paths(
                &spec,
                preset.as_deref(),
                sidescroller,
                weapon.as_deref(),
                &overrides,
                &out,
            ) {
                eprintln!("watch render error: {err:#}");
            }
            println!("watching '{}' (Ctrl+C to stop)...", spec.display());

            let sleep_dur = Duration::from_millis(interval_ms.max(100));
            while !stop.load(Ordering::SeqCst) {
                std::thread::sleep(sleep_dur);
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                let cur_spec = file_stamp(&spec);
                let cur_preset = preset.as_deref().and_then(file_stamp);
                let cur_weapon = weapon.as_deref().and_then(file_stamp);
                if cur_spec != last_spec_stamp
                    || cur_preset != last_preset_stamp
                    || cur_weapon != last_weapon_stamp
                {
                    last_spec_stamp = cur_spec;
                    last_preset_stamp = cur_preset;
                    last_weapon_stamp = cur_weapon;
                    if let Err(err) = render_once_from_paths(
                        &spec,
                        preset.as_deref(),
                        sidescroller,
                        weapon.as_deref(),
                        &overrides,
                        &out,
                    ) {
                        eprintln!("watch render error: {err:#}");
                    }
                }
            }
        }
        Commands::Serve { dir, port } => {
            run_serve(&dir, port)?;
        }
        Commands::Gallery { out } => {
            if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
                fs::create_dir_all(parent).with_context(|| {
                    format!("failed to create directory '{}'", parent.display())
                })?;
            }
            let tmp = out.with_extension("html.tmp");
            fs::write(&tmp, dynamic_gallery::render_dynamic_gallery_html())
                .with_context(|| format!("failed to write '{}'", tmp.display()))?;
            fs::rename(&tmp, &out).with_context(|| {
                format!("failed to move '{}' to '{}'", tmp.display(), out.display())
            })?;
            println!("wrote universal dynamic gallery -> {}", out.display());
        }
        Commands::Vfx {
            spec,
            out,
            size,
            directions,
        } => {
            let raw = fs::read_to_string(&spec)
                .with_context(|| format!("failed to read VFX spec '{}'", spec.display()))?;
            let mut vfx: pixelsprite_vfx::VfxSpec = serde_json::from_str(&raw)
                .with_context(|| format!("failed to parse VFX spec '{}'", spec.display()))?;
            if let Some(sz) = size {
                let base = vfx.cell as f32;
                vfx.cell = sz;
                vfx.dots_per_unit *= sz as f32 / base;
            }
            let dirs_override = match directions {
                Some(5) => Some(pixelsprite_core::default_directions_5()),
                Some(8) => Some(pixelsprite_core::default_directions_8()),
                Some(other) => anyhow::bail!("unsupported --directions {other}; expected 5 or 8"),
                None => None,
            };
            let res = pixelsprite_vfx::render_and_export_vfx(&vfx, dirs_override.as_deref(), &out)?;
            println!(
                "rendered VFX '{}' -> {} ({} frames, {} colors, stray={}, crumbs={}, clip={}, empty={}, png={} B, {} ms)",
                vfx.id,
                res.output_dir.display(),
                res.validation.frame_count,
                res.validation.palette_colors,
                res.validation.stray_dots,
                res.validation.crumbs,
                res.validation.clipped_frames,
                res.validation.empty_frames,
                res.validation.png_bytes,
                res.validation.duration_ms
            );
        }
        Commands::VfxBatch {
            input_dir,
            out,
            size,
            directions,
        } => {
            let dirs_override = match directions {
                Some(5) => Some(pixelsprite_core::default_directions_5()),
                Some(8) => Some(pixelsprite_core::default_directions_8()),
                Some(other) => anyhow::bail!("unsupported --directions {other}; expected 5 or 8"),
                None => None,
            };
            let mut files = Vec::new();
            for entry in fs::read_dir(&input_dir)
                .with_context(|| format!("failed to read '{}'", input_dir.display()))?
            {
                let path = entry?.path();
                if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("json") {
                    files.push(path);
                }
            }
            files.sort();
            fs::create_dir_all(&out)?;
            let mut ok_count = 0usize;
            for path in &files {
                let raw = fs::read_to_string(path)
                    .with_context(|| format!("failed to read VFX spec '{}'", path.display()))?;
                let mut vfx: pixelsprite_vfx::VfxSpec = serde_json::from_str(&raw)
                    .with_context(|| format!("failed to parse VFX spec '{}'", path.display()))?;
                if let Some(sz) = size {
                    let base = vfx.cell as f32;
                    vfx.cell = sz;
                    vfx.dots_per_unit *= sz as f32 / base;
                }
                let res = pixelsprite_vfx::render_and_export_vfx(
                    &vfx,
                    dirs_override.as_deref(),
                    &out.join(&vfx.id),
                )?;
                println!(
                    "vfx '{}' ok={} clip={} empty={} stray={} crumbs={} colors={} png={} B ({} ms)",
                    vfx.id,
                    res.validation.ok,
                    res.validation.clipped_frames,
                    res.validation.empty_frames,
                    res.validation.stray_dots,
                    res.validation.crumbs,
                    res.validation.palette_colors,
                    res.validation.png_bytes,
                    res.validation.duration_ms
                );
                if res.validation.ok {
                    ok_count += 1;
                }
            }
            println!("vfx-batch complete: {ok_count}/{} succeeded", files.len());
        }
        Commands::VfxPreset {
            preset,
            out,
            id,
            size,
            directions,
            split,
            palette,
        } => {
            let eff_id = id.unwrap_or_else(|| preset.clone());
            let parsed_pal = match palette {
                Some(ref raw) => {
                    let parts: Vec<String> = raw.split(',').map(|s| s.trim().to_string()).collect();
                    if parts.len() != 4 {
                        anyhow::bail!(
                            "--palette must contain exactly 4 comma-separated #RRGGBB hex colors"
                        );
                    }
                    Some([
                        parts[0].clone(),
                        parts[1].clone(),
                        parts[2].clone(),
                        parts[3].clone(),
                    ])
                }
                None => None,
            };
            let dirs_override = match directions {
                Some(5) => Some(pixelsprite_core::default_directions_5()),
                Some(8) => Some(pixelsprite_core::default_directions_8()),
                Some(other) => anyhow::bail!("unsupported --directions {other}; expected 5 or 8"),
                None => None,
            };
            let overrides = pixelsprite_vfx::VfxOverrides {
                cell: size,
                split,
                palette: parsed_pal,
                directions: dirs_override,
                ..Default::default()
            };
            let vfx = pixelsprite_vfx::build_preset_vfx(&preset, &eff_id, &overrides)?;
            let res = pixelsprite_vfx::render_and_export_vfx(&vfx, None, &out)?;
            println!(
                "rendered preset VFX '{}' -> {} ({} frames, {} colors, clip={}, empty={}, png={} B, {} ms)",
                vfx.id,
                res.output_dir.display(),
                res.validation.frame_count,
                res.validation.palette_colors,
                res.validation.clipped_frames,
                res.validation.empty_frames,
                res.validation.png_bytes,
                res.validation.duration_ms
            );
        }
        Commands::World { spec, out } => {
            let raw = fs::read_to_string(&spec)
                .with_context(|| format!("failed to read world spec '{}'", spec.display()))?;
            let world: pixelsprite_world::WorldSpec = serde_json::from_str(&raw)
                .with_context(|| format!("failed to parse world spec '{}'", spec.display()))?;
            let res = pixelsprite_world::render_and_export_world(&world, &out)?;
            println!(
                "rendered world '{}' -> {} ({}x{}, {} parallax layers, {} tiles, {} buildings, {} ms)",
                world.id,
                res.output_dir.display(),
                res.validation.width,
                res.validation.height,
                res.validation.parallax_layers,
                res.validation.tile_count,
                res.validation.building_count,
                res.validation.duration_ms
            );
        }
        Commands::Validate { spec } => {
            let loaded = load_spec(&spec)?;
            println!("valid: {} ({} parts)", loaded.id, loaded.parts.len());
        }
        Commands::Schema { example } => {
            let schema = schemars::schema_for!(MonsterSpec);
            let json = if example {
                let bundle = SchemaWithExample {
                    schema,
                    example: compact_example_spec(),
                };
                serde_json::to_string_pretty(&bundle)
                    .context("failed to serialize schema bundle")?
            } else {
                serde_json::to_string_pretty(&schema).context("failed to serialize schema")?
            };
            println!("{json}");
        }
    }

    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err:#}");
        std::process::exit(1);
    }
}
