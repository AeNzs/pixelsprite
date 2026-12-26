use std::fs;
use std::path::Path;
use std::time::Instant;

use anyhow::{bail, Context, Result};
use clap::ValueEnum;
use pixelsprite_core::{
    apply_seed_variation, default_directions_5, default_directions_8, effective_hash,
    validate_preset, validate_spec, MonsterSpec, OutlineStyle, RenderPreset, GENERATOR_VERSION,
};
use pixelsprite_export::{pack_and_export, ExportResult};
use pixelsprite_mesh::build_monster_mesh;
use pixelsprite_pixel::process_frames;
use pixelsprite_render::render_all_frames;
use pixelsprite_rig::build_rig;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum OutlineArg {
    Tinted,
    Ink,
}

#[derive(Debug, Clone)]
pub(crate) struct PresetOverrides {
    pub(crate) size: Option<u32>,
    pub(crate) directions: Option<u32>,
    pub(crate) outline: Option<OutlineArg>,
    pub(crate) vary_seed: bool,
    pub(crate) seed: Option<u64>,
}

pub(crate) fn load_spec(path: &Path) -> Result<MonsterSpec> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("failed to read spec file '{}'", path.display()))?;
    let spec: MonsterSpec = serde_json::from_str(&raw)
        .with_context(|| format!("failed to parse JSON spec '{}'", path.display()))?;
    validate_spec(&spec)
        .with_context(|| format!("spec validation failed for '{}'", path.display()))?;
    Ok(spec)
}

pub(crate) fn load_preset(path: Option<&Path>) -> Result<RenderPreset> {
    let preset = match path {
        Some(p) => {
            let raw = fs::read_to_string(p)
                .with_context(|| format!("failed to read preset file '{}'", p.display()))?;
            serde_json::from_str::<RenderPreset>(&raw)
                .with_context(|| format!("failed to parse preset JSON '{}'", p.display()))?
        }
        None => RenderPreset::default(),
    };
    validate_preset(&preset).context("invalid base render preset")?;
    Ok(preset)
}

pub(crate) fn build_effective_preset(
    base: &RenderPreset,
    overrides: &PresetOverrides,
) -> Result<RenderPreset> {
    let mut preset = base.clone();

    if let Some(size) = overrides.size {
        preset.sprite_size = size;
    }

    if let Some(dirs) = overrides.directions {
        preset.directions = match dirs {
            5 => default_directions_5(),
            8 => default_directions_8(),
            other => bail!("unsupported --directions {other}; expected 5 or 8"),
        };
    }

    if let Some(outline) = overrides.outline {
        preset.outline_style = match outline {
            OutlineArg::Tinted => OutlineStyle::TintedDark,
            OutlineArg::Ink => OutlineStyle::SingleDarkInk,
        };
    }

    if overrides.vary_seed {
        preset.vary_seed = true;
    }

    validate_preset(&preset).context("invalid effective render preset")?;
    Ok(preset)
}

pub(crate) fn apply_spec_overrides(spec: &MonsterSpec, overrides: &PresetOverrides) -> MonsterSpec {
    let mut out = spec.clone();
    if let Some(seed) = overrides.seed {
        out.seed = seed;
    }
    out
}

pub(crate) fn prepare_render_spec(
    spec: &MonsterSpec,
    preset: &RenderPreset,
) -> Result<(MonsterSpec, String)> {
    validate_spec(spec)?;
    let render_spec = if preset.vary_seed {
        apply_seed_variation(spec)?
    } else {
        spec.clone()
    };
    let hash = effective_hash(&render_spec, preset, GENERATOR_VERSION)?;
    Ok((render_spec, hash))
}

pub(crate) fn render_single_spec(
    spec: &MonsterSpec,
    preset: &RenderPreset,
    out_dir: &Path,
) -> Result<ExportResult> {
    validate_preset(preset)?;
    let (render_spec, hash) = prepare_render_spec(spec, preset)?;

    let start = Instant::now();
    let mesh = build_monster_mesh(&render_spec).context("failed to build monster mesh")?;
    let rig = build_rig(render_spec.archetype, &mesh);
    let (framing, rendered) = render_all_frames(&mesh, &rig, preset);
    let sprites = process_frames(&rendered, preset);
    let duration_ms = start.elapsed().as_millis() as u64;

    let result = pack_and_export(
        &render_spec,
        preset,
        &framing,
        &sprites,
        &hash,
        duration_ms,
        out_dir,
    )
    .context("failed to export sprite bundle")?;

    if !result.validation.ok {
        bail!(
            "validation failed for '{}': {}",
            render_spec.id,
            result.validation.errors.join("; ")
        );
    }

    Ok(result)
}
