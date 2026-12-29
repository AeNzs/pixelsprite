use std::collections::BTreeMap;

use serde::Serialize;

use crate::preset::RenderPreset;
use crate::spec::{CoreError, MonsterSpec, PIPELINE_REV};
use crate::validate::{parse_hex_color, validate_spec};

#[derive(Serialize)]
struct EffectiveHashPayload<'a> {
    spec: &'a MonsterSpec,
    preset: &'a RenderPreset,
    generator_version: &'a str,
    pipeline_rev: u32,
}

pub fn blake3_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

pub fn spec_hash(spec: &MonsterSpec) -> Result<String, CoreError> {
    let bytes = serde_json::to_vec(spec)?;
    Ok(blake3_hex(&bytes))
}

pub fn effective_hash_with_rev(
    spec: &MonsterSpec,
    preset: &RenderPreset,
    generator_version: &str,
    pipeline_rev: u32,
) -> Result<String, CoreError> {
    let payload = EffectiveHashPayload {
        spec,
        preset,
        generator_version,
        pipeline_rev,
    };
    let bytes = serde_json::to_vec(&payload)?;
    Ok(blake3_hex(&bytes))
}

pub fn effective_hash(
    spec: &MonsterSpec,
    preset: &RenderPreset,
    generator_version: &str,
) -> Result<String, CoreError> {
    effective_hash_with_rev(spec, preset, generator_version, PIPELINE_REV)
}

pub(crate) fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn seed_for_material(seed: u64, mat_name: &str) -> u64 {
    let mut state = splitmix64(seed);
    for &b in mat_name.as_bytes() {
        state = splitmix64(state ^ u64::from(b));
    }
    state
}

fn unit_signed(rng_val: u64) -> f32 {
    let unit = (rng_val >> 40) as f32 / ((1u64 << 24) - 1) as f32;
    unit * 2.0 - 1.0
}

fn rgb_to_hsv(rgb: [u8; 3]) -> (f32, f32, f32) {
    let r = f32::from(rgb[0]) / 255.0;
    let g = f32::from(rgb[1]) / 255.0;
    let b = f32::from(rgb[2]) / 255.0;

    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;

    let h = if delta <= 1e-6 {
        0.0
    } else if (max - r).abs() <= 1e-6 {
        60.0 * (((g - b) / delta).rem_euclid(6.0))
    } else if (max - g).abs() <= 1e-6 {
        60.0 * (((b - r) / delta) + 2.0)
    } else {
        60.0 * (((r - g) / delta) + 4.0)
    };
    let s = if max <= 1e-6 { 0.0 } else { delta / max };
    (h, s, max)
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);

    let c = v * s;
    let x = c * (1.0 - (((h / 60.0).rem_euclid(2.0)) - 1.0).abs());
    let m = v - c;

    let (r1, g1, b1) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };

    [
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

pub fn apply_seed_variation(spec: &MonsterSpec) -> Result<MonsterSpec, CoreError> {
    validate_spec(spec)?;
    let mut varied_palette = BTreeMap::new();
    for (name, hex) in &spec.palette_groups {
        let rgb = parse_hex_color(hex)?;
        let (h, s, v) = rgb_to_hsv(rgb);
        let r1 = seed_for_material(spec.seed, name);
        let r2 = splitmix64(r1);
        let hue_shift = unit_signed(r1) * 12.0;
        let val_shift = unit_signed(r2) * 0.06;
        let out_rgb = hsv_to_rgb(h + hue_shift, s, (v + val_shift).clamp(0.0, 1.0));
        varied_palette.insert(
            name.clone(),
            format!("#{:02x}{:02x}{:02x}", out_rgb[0], out_rgb[1], out_rgb[2]),
        );
    }
    let mut out = spec.clone();
    out.palette_groups = varied_palette;
    Ok(out)
}
