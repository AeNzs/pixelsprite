mod batch;
mod gallery;
mod pipeline;

use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use pixelsprite_core::{
    Archetype, BoneTag, MonsterSpec, OutlineMode, PartSpec, ShapeKind, SCHEMA_VERSION,
};
use serde::Serialize;

use crate::batch::{run_batch, BatchStatus};
use crate::pipeline::{
    apply_spec_overrides, build_effective_preset, load_preset, load_spec, render_single_spec,
    OutlineArg, PresetOverrides,
};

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
        /// Sprite cell size in pixels (32, 64, or 128)
        #[arg(long)]
        size: Option<u32>,
        /// Number of camera directions (5 or 8)
        #[arg(long)]
        directions: Option<u32>,
        /// Outline color style (tinted or ink)
        #[arg(long, value_enum)]
        outline: Option<OutlineArg>,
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
        /// Sprite cell size in pixels (32, 64, or 128)
        #[arg(long)]
        size: Option<u32>,
        /// Number of camera directions (5 or 8)
        #[arg(long)]
        directions: Option<u32>,
        /// Outline color style (tinted or ink)
        #[arg(long, value_enum)]
        outline: Option<OutlineArg>,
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
            },
        ],
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Render {
            spec,
            out,
            preset,
            size,
            directions,
            outline,
            vary_seed,
            seed,
        } => {
            let loaded_spec = load_spec(&spec)?;
            let base_preset = load_preset(preset.as_deref())?;
            let overrides = PresetOverrides {
                size,
                directions,
                outline,
                vary_seed,
                seed,
            };
            let effective_preset = build_effective_preset(&base_preset, &overrides)?;
            let effective_spec = apply_spec_overrides(&loaded_spec, &overrides);
            let result = render_single_spec(&effective_spec, &effective_preset, &out)?;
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
        }
        Commands::Batch {
            input_dir,
            out,
            preset,
            size,
            directions,
            outline,
            vary_seed,
            resume,
            jobs,
        } => {
            let base_preset = load_preset(preset.as_deref())?;
            let overrides = PresetOverrides {
                size,
                directions,
                outline,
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
