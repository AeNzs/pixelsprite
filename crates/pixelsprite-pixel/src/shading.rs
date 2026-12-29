use glam::Vec3;
use pixelsprite_core::{MaterialFinish, ShadingMode};
use pixelsprite_render::GBuffer;

/// View-space key light direction (top-left of screen, toward viewer).
fn key_light_dir() -> Vec3 {
    Vec3::new(-0.48, 0.72, 0.50).normalize()
}

const BAYER_2X2: [[f32; 2]; 2] = [[0.0, 2.0], [3.0, 1.0]];

const NEIGHBORS_8: [(i32, i32); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

fn bayer_threshold_2x2(x: u32, y: u32) -> f32 {
    // Maps 0..=3 into (-0.375, +0.125, +0.375, -0.125) centered around 0.0
    (BAYER_2X2[(y & 1) as usize][(x & 1) as usize] + 0.5) / 4.0 - 0.5
}

fn three_tone_colors(base_rgb: [u8; 3]) -> ([u8; 3], [u8; 3], [u8; 3]) {
    let [r, g, b] = base_rgb;
    let shadow = [
        (f32::from(r) * 0.66) as u8,
        (f32::from(g) * 0.65) as u8,
        ((f32::from(b) * 0.75) as u8).saturating_add(6),
    ];
    let highlight = [
        (f32::from(r) * 1.20 + 8.0).min(255.0) as u8,
        (f32::from(g) * 1.19 + 7.0).min(255.0) as u8,
        (f32::from(b) * 1.12 + 2.0).min(255.0) as u8,
    ];
    (shadow, base_rgb, highlight)
}

fn effective_light_score(view_normal: Vec3, finish: MaterialFinish, ao_penalty: f32) -> (f32, f32) {
    let n = view_normal.normalize_or_zero();
    let light = key_light_dir();
    let raw_ndotl = n.dot(light);
    let half = (light + Vec3::Z).normalize_or_zero();
    let spec_exp = match finish {
        MaterialFinish::Matte => 18,
        MaterialFinish::Metal => 12,
        MaterialFinish::Glossy => 28,
    };
    let spec = n.dot(half).max(0.0).powi(spec_exp);

    let modulated = match finish {
        MaterialFinish::Matte => raw_ndotl,
        MaterialFinish::Metal => (raw_ndotl - 0.18) * 1.30 + 0.18 + spec * 0.45,
        MaterialFinish::Glossy => raw_ndotl + spec * 0.35,
    };

    (modulated - ao_penalty, spec)
}

fn crease_ao_penalty(gbuffer: &GBuffer, x: i32, y: i32, idx: usize) -> f32 {
    let my_depth = gbuffer.depth[idx];
    let wi = gbuffer.width as i32;
    let hi = gbuffer.height as i32;
    let w = gbuffer.width as usize;

    let mut closer_neighbors = 0u8;
    for (dx, dy) in NEIGHBORS_8 {
        let nx = x + dx;
        let ny = y + dy;
        if nx < 0 || nx >= wi || ny < 0 || ny >= hi {
            continue;
        }
        let nidx = (ny as usize) * w + (nx as usize);
        if gbuffer.alpha[nidx] > 0 && (gbuffer.depth[nidx] - my_depth) > 0.08 {
            closer_neighbors += 1;
        }
    }

    if closer_neighbors >= 4 {
        0.30
    } else if closer_neighbors >= 2 {
        0.22
    } else {
        0.0
    }
}

pub(crate) struct ShadeSample {
    pub base_rgb: [u8; 3],
    pub view_normal: Vec3,
    pub finish: MaterialFinish,
    pub emissive: bool,
    pub ao_penalty: f32,
    pub px: (u32, u32),
}

pub(crate) fn shade_pixel_with_mode(sample: ShadeSample, mode: ShadingMode) -> [u8; 3] {
    let [r, g, b] = sample.base_rgb;
    if sample.emissive {
        return [
            (f32::from(r) * 1.06 + 4.0).min(255.0) as u8,
            (f32::from(g) * 1.06 + 4.0).min(255.0) as u8,
            (f32::from(b) * 1.06 + 4.0).min(255.0) as u8,
        ];
    }

    let (score, spec) = effective_light_score(sample.view_normal, sample.finish, sample.ao_penalty);

    match mode {
        ShadingMode::Toon3 => {
            let (shadow, mid, highlight) = three_tone_colors(sample.base_rgb);
            if score < 0.15 {
                shadow
            } else if score < 0.58 {
                mid
            } else {
                highlight
            }
        }
        ShadingMode::Toon3Dither => {
            let (shadow, mid, highlight) = three_tone_colors(sample.base_rgb);
            // Ordered 2x2 Bayer dithering over transition bands around 0.15 and 0.58
            // so the sprite still uses strictly 3 exact colors per material.
            let dither = bayer_threshold_2x2(sample.px.0, sample.px.1) * 0.14;
            if score + dither < 0.15 {
                shadow
            } else if score + dither < 0.58 {
                mid
            } else {
                highlight
            }
        }
        ShadingMode::Toon5 => {
            if score >= 0.85 || spec > 0.55 {
                [
                    (f32::from(r) * 1.30 + 14.0).min(255.0) as u8,
                    (f32::from(g) * 1.28 + 12.0).min(255.0) as u8,
                    (f32::from(b) * 1.20 + 6.0).min(255.0) as u8,
                ]
            } else if score >= 0.58 {
                [
                    (f32::from(r) * 1.16 + 6.0).min(255.0) as u8,
                    (f32::from(g) * 1.15 + 5.0).min(255.0) as u8,
                    (f32::from(b) * 1.10 + 2.0).min(255.0) as u8,
                ]
            } else if score >= 0.22 {
                sample.base_rgb
            } else if score >= -0.05 {
                [
                    (f32::from(r) * 0.72) as u8,
                    (f32::from(g) * 0.70) as u8,
                    ((f32::from(b) * 0.80) as u8).saturating_add(5),
                ]
            } else {
                [
                    (f32::from(r) * 0.50) as u8,
                    (f32::from(g) * 0.49) as u8,
                    ((f32::from(b) * 0.62) as u8).saturating_add(8),
                ]
            }
        }
    }
}

pub(crate) fn shade_gbuffer(gbuffer: &GBuffer, mode: ShadingMode) -> Vec<[u8; 4]> {
    let w = gbuffer.width as usize;
    let h = gbuffer.height as usize;
    let len = w.saturating_mul(h);
    let mut out = vec![[0, 0, 0, 0]; len];

    for y in 0..gbuffer.height {
        for x in 0..gbuffer.width {
            let idx = (y as usize) * w + (x as usize);
            if gbuffer.alpha.get(idx).copied().unwrap_or(0) > 0 {
                let base_rgb = gbuffer.color_base.get(idx).copied().unwrap_or([0, 0, 0]);
                let view_normal = gbuffer.normal.get(idx).copied().unwrap_or(Vec3::Z);
                let finish = gbuffer.finish.get(idx).copied().unwrap_or_default();
                let emissive = gbuffer.emissive.get(idx).copied().unwrap_or(false);
                let ao_penalty = if emissive {
                    0.0
                } else {
                    crease_ao_penalty(gbuffer, x as i32, y as i32, idx)
                };
                let shaded = shade_pixel_with_mode(
                    ShadeSample {
                        base_rgb,
                        view_normal,
                        finish,
                        emissive,
                        ao_penalty,
                        px: (x, y),
                    },
                    mode,
                );
                out[idx] = [shaded[0], shaded[1], shaded[2], 255];
            }
        }
    }

    out
}
