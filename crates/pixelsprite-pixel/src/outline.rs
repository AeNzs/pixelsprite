use pixelsprite_core::{OutlineMode, OutlineStyle, RenderPreset};
use pixelsprite_render::GBuffer;

use crate::shading::shade_gbuffer;

const NEIGHBORS_4: [(i32, i32); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];
const INTERIOR_DEPTH_THRESHOLD: f32 = 0.18;
const INTERIOR_NORMAL_DOT_THRESHOLD: f32 = 0.35;

fn outline_color(base_rgb: [u8; 3], preset: &RenderPreset) -> [u8; 3] {
    match preset.outline_style {
        OutlineStyle::TintedDark => {
            let [r, g, b] = base_rgb;
            [
                (f32::from(r) * 0.28) as u8,
                (f32::from(g) * 0.28) as u8,
                ((f32::from(b) * 0.34) as u8).saturating_add(6),
            ]
        }
        OutlineStyle::SingleDarkInk => preset.single_ink_color,
    }
}

pub fn shade_and_outline(gbuffer: &GBuffer, preset: &RenderPreset) -> Vec<[u8; 4]> {
    let w = gbuffer.width as usize;
    let h = gbuffer.height as usize;
    let shaded = shade_gbuffer(gbuffer, preset.shading);
    let mut out = shaded.clone();

    if w == 0 || h == 0 || shaded.len() < w.saturating_mul(h) {
        return out;
    }

    let wi = gbuffer.width as i32;
    let hi = gbuffer.height as i32;

    for y in 0..hi {
        for x in 0..wi {
            let idx = (y as usize) * w + (x as usize);
            let is_opaque = gbuffer.alpha[idx] > 0;

            if !is_opaque {
                // Silhouette outline: transparent pixel adjacent to opaque neighbor with OutlineMode != None
                let mut best_neighbor: Option<(usize, f32)> = None;
                for (dx, dy) in NEIGHBORS_4 {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx < 0 || nx >= wi || ny < 0 || ny >= hi {
                        continue;
                    }
                    let nidx = (ny as usize) * w + (nx as usize);
                    if gbuffer.alpha[nidx] == 0 {
                        continue;
                    }
                    let eligible = match gbuffer.outline_mode[nidx] {
                        OutlineMode::Full | OutlineMode::SilhouetteOnly => true,
                        OutlineMode::None => false,
                    };
                    if !eligible {
                        continue;
                    }
                    let ndepth = gbuffer.depth[nidx];
                    match best_neighbor {
                        None => best_neighbor = Some((nidx, ndepth)),
                        Some((_, best_depth)) if ndepth > best_depth => {
                            best_neighbor = Some((nidx, ndepth));
                        }
                        Some(_) => {}
                    }
                }
                if let Some((nidx, _)) = best_neighbor {
                    let ink = outline_color(gbuffer.color_base[nidx], preset);
                    out[idx] = [ink[0], ink[1], ink[2], 255];
                }
            } else {
                // Interior outline only on OutlineMode::Full pixels
                let allow_interior = match gbuffer.outline_mode[idx] {
                    OutlineMode::Full => !gbuffer.emissive.get(idx).copied().unwrap_or(false),
                    OutlineMode::SilhouetteOnly | OutlineMode::None => false,
                };
                if !allow_interior {
                    continue;
                }

                let my_part = gbuffer.part_id[idx];
                let my_depth = gbuffer.depth[idx];
                let my_normal = gbuffer.normal[idx];

                for (dx, dy) in NEIGHBORS_4 {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx < 0 || nx >= wi || ny < 0 || ny >= hi {
                        continue;
                    }
                    let nidx = (ny as usize) * w + (nx as usize);
                    if gbuffer.alpha[nidx] == 0 {
                        continue;
                    }
                    let neighbor_participates = match gbuffer.outline_mode[nidx] {
                        OutlineMode::Full | OutlineMode::SilhouetteOnly => true,
                        OutlineMode::None => false,
                    };
                    if !neighbor_participates {
                        continue;
                    }
                    let npart = gbuffer.part_id[nidx];
                    let ndepth = gbuffer.depth[nidx];
                    if my_part != npart
                        && my_depth < ndepth
                        && ((ndepth - my_depth) > INTERIOR_DEPTH_THRESHOLD
                            || my_normal.dot(gbuffer.normal[nidx]) < INTERIOR_NORMAL_DOT_THRESHOLD)
                    {
                        let ink = outline_color(gbuffer.color_base[idx], preset);
                        out[idx] = [ink[0], ink[1], ink[2], 255];
                        break;
                    }
                }
            }
        }
    }

    out
}
