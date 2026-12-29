use glam::Vec2;
use image::{Rgba, RgbaImage};
use pixelsprite_core::parse_hex_color;
use pixelsprite_vfx::noise::{fbm_periodic, lerp, vn, Mulberry32};

use crate::spec::{ParallaxSpec, WorldError};

const BAYER2X2: [[f32; 2]; 2] = [[-0.25, 0.25], [0.25, -0.25]];

#[inline]
fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let k = t.clamp(0.0, 1.0);
    [
        lerp(a[0] as f32, b[0] as f32, k).round() as u8,
        lerp(a[1] as f32, b[1] as f32, k).round() as u8,
        lerp(a[2] as f32, b[2] as f32, k).round() as u8,
    ]
}

#[inline]
fn scale_rgb(c: [u8; 3], f: f32) -> [u8; 3] {
    [
        (c[0] as f32 * f).round().clamp(0.0, 255.0) as u8,
        (c[1] as f32 * f).round().clamp(0.0, 255.0) as u8,
        (c[2] as f32 * f).round().clamp(0.0, 255.0) as u8,
    ]
}

#[inline]
fn mix_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    lerp_rgb(a, b, t)
}

#[inline]
fn put_wrapped(img: &mut RgbaImage, x: i32, y: i32, color: Rgba<u8>) {
    let w = img.width() as i32;
    let h = img.height() as i32;
    if y < 0 || y >= h || w == 0 {
        return;
    }
    let wx = x.rem_euclid(w) as u32;
    img.put_pixel(wx, y as u32, color);
}

#[inline]
fn alpha_blend_wrapped(img: &mut RgbaImage, x: i32, y: i32, rgb: [u8; 3], alpha: f32) {
    let w = img.width() as i32;
    let h = img.height() as i32;
    if y < 0 || y >= h || w == 0 || alpha <= 0.01 {
        return;
    }
    let wx = x.rem_euclid(w) as u32;
    let dst = img.get_pixel(wx, y as u32);
    let a = alpha.clamp(0.0, 1.0);
    let da = dst[3] as f32 / 255.0;
    let out_a = a + da * (1.0 - a);
    if out_a <= 1e-4 {
        return;
    }
    let r = (rgb[0] as f32 * a + dst[0] as f32 * da * (1.0 - a)) / out_a;
    let g = (rgb[1] as f32 * a + dst[1] as f32 * da * (1.0 - a)) / out_a;
    let b = (rgb[2] as f32 * a + dst[2] as f32 * da * (1.0 - a)) / out_a;
    img.put_pixel(
        wx,
        y as u32,
        Rgba([
            r.round().clamp(0.0, 255.0) as u8,
            g.round().clamp(0.0, 255.0) as u8,
            b.round().clamp(0.0, 255.0) as u8,
            (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
        ]),
    );
}

fn fill_rect_wrapped(img: &mut RgbaImage, x0: i32, y0: i32, w: i32, h: i32, c: Rgba<u8>) {
    for dy in 0..h {
        for dx in 0..w {
            put_wrapped(img, x0 + dx, y0 + dy, c);
        }
    }
}

fn draw_line_wrapped(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    thickness: i32,
    c: Rgba<u8>,
) {
    let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = lerp(x0 as f32, x1 as f32, t).round() as i32;
        let y = lerp(y0 as f32, y1 as f32, t).round() as i32;
        let half = (thickness / 2).max(0);
        for dy in -half..=half {
            for dx in -half..=half {
                put_wrapped(img, x + dx, y + dy, c);
            }
        }
    }
}

pub struct ParallaxLayers {
    pub sky: RgbaImage,
    pub far: RgbaImage,
    pub mid: RgbaImage,
    pub near: RgbaImage,
}

fn build_sky_layer(spec: &ParallaxSpec, seed: u64) -> Result<RgbaImage, WorldError> {
    let w = spec.width;
    let h = spec.height;
    let sky = [
        parse_hex_color(&spec.sky_ramp[0])?,
        parse_hex_color(&spec.sky_ramp[1])?,
        parse_hex_color(&spec.sky_ramp[2])?,
        parse_hex_color(&spec.sky_ramp[3])?,
    ];
    let moon_c = parse_hex_color(&spec.moon_color)?;
    let ember_c = parse_hex_color(&spec.ember_color)?;
    let mut img = RgbaImage::new(w, h);

    // Multi-band Bayer 2x2 dithered apocalyptic dusk gradient.
    for y in 0..h {
        let v = y as f32 / h.max(1) as f32;
        let band_f = v * 3.0;
        let bi = (band_f.floor() as usize).min(2);
        let frac = band_f - bi as f32;
        for x in 0..w {
            let bayer = BAYER2X2[(y & 1) as usize][(x & 1) as usize];
            let pick = if frac + bayer * 0.65 > 0.52 {
                bi + 1
            } else {
                bi
            };
            let c = sky[pick.min(3)];
            img.put_pixel(x, y, Rgba([c[0], c[1], c[2], 255]));
        }
    }

    // Eclipsed blood-crimson moon with subtle corona ring & atmospheric dither halo.
    let mx = (w as f32 * 0.72) as i32;
    let my = (h as f32 * 0.25) as i32;
    let mr = (h as f32 * 0.145) as i32;
    for dy in -(mr * 2)..=(mr * 2) {
        for dx in -(mr * 2)..=(mr * 2) {
            let dist = ((dx * dx + dy * dy) as f32).sqrt();
            let px = mx + dx;
            let py = my + dy;
            if py < 0 || py >= h as i32 {
                continue;
            }
            if dist <= mr as f32 {
                let ndx = dx as f32 / mr.max(1) as f32;
                let ndy = dy as f32 / mr.max(1) as f32;
                let crater = vn(
                    Vec2::new((ndx + 1.0) * 3.5, (ndy + 1.0) * 3.5),
                    Vec2::splat(32.0),
                );
                let eclipse_d = ((dx + mr / 4).pow(2) + (dy - mr / 6).pow(2)) as f32;
                let is_umbra = eclipse_d.sqrt() < mr as f32 * 0.78;
                let col = if is_umbra {
                    mix_rgb(sky[0], moon_c, 0.24 + crater * 0.18)
                } else if ndx * -0.4 + ndy * -0.5 + crater * 0.3 > 0.32 {
                    lerp_rgb(moon_c, [255, 224, 180], 0.35)
                } else {
                    mix_rgb(moon_c, sky[2], 0.25)
                };
                put_wrapped(&mut img, px, py, Rgba([col[0], col[1], col[2], 255]));
            } else if dist <= mr as f32 * 1.85 {
                let t = 1.0 - (dist - mr as f32) / (mr as f32 * 0.85);
                let bayer = BAYER2X2[(py & 1) as usize][(px.rem_euclid(w as i32) & 1) as usize];
                if t * 0.55 + bayer * 0.3 > 0.24 {
                    let col = lerp_rgb(moon_c, sky[2], 0.45);
                    alpha_blend_wrapped(&mut img, px, py, col, t * 0.32);
                }
            }
        }
    }

    // Wide horizontal storm/ash cloud bands with smooth horizon-facing rim light (horizontally periodic).
    let cloud_dark = scale_rgb(sky[0], 0.85);
    let cloud_mid = mix_rgb(sky[1], [78, 48, 62], 0.55);
    let cloud_rim = mix_rgb(sky[2], ember_c, 0.38);
    for y in 0..(h * 68 / 100) {
        let v = y as f32 / h.max(1) as f32;
        for x in 0..w {
            let u = x as f32 / w.max(1) as f32;
            let n = fbm_periodic(
                Vec2::new(u * 4.0 + 1.3, v * 11.0 + 0.7),
                Vec2::new(4.0, 24.0),
            );
            let n2 = fbm_periodic(
                Vec2::new(u * 10.0 + 3.1, v * 18.0 + 2.2),
                Vec2::new(10.0, 32.0),
            );
            let wisp_1 = (1.0 - ((v - 0.14).abs() / 0.09)).max(0.0);
            let wisp_2 = (1.0 - ((v - 0.34).abs() / 0.11)).max(0.0);
            let wisp_3 = (1.0 - ((v - 0.52).abs() / 0.10)).max(0.0);
            let band = wisp_1.max(wisp_2).max(wisp_3);
            let density = (n * 0.65 + n2 * 0.35) + band * 0.42 - 0.78;
            if density > 0.0 {
                // Smooth warm rim tint along lower wisps facing the burning horizon (no hard cutoff).
                let rim_strength = (v / 0.55).clamp(0.0, 1.0);
                let col = if density < 0.055 && rim_strength > 0.25 {
                    mix_rgb(cloud_mid, cloud_rim, rim_strength)
                } else if density < 0.16 {
                    cloud_mid
                } else {
                    cloud_dark
                };
                let a = (density * 6.5).clamp(0.28, 0.78);
                alpha_blend_wrapped(&mut img, x as i32, y as i32, col, a);
            }
        }
    }

    // Subtle drifting stars & high-altitude glowing embers.
    let mut rng = Mulberry32::new(seed ^ 0x101);
    for _ in 0..70 {
        let sx = (rng.next_f32() * w as f32) as i32;
        let sy = (rng.next_f32() * (h as f32 * 0.45)) as i32;
        let bright = rng.next_f32() > 0.6;
        let c = if bright {
            [255, 226, 200]
        } else {
            mix_rgb(sky[2], [240, 200, 185], 0.5)
        };
        alpha_blend_wrapped(&mut img, sx, sy, c, if bright { 0.85 } else { 0.45 });
    }
    for _ in 0..55 {
        let ex = (rng.next_f32() * w as f32) as i32;
        let ey = (h as f32 * (0.28 + rng.next_f32() * 0.68)) as i32;
        let c = if rng.next_f32() > 0.4 {
            ember_c
        } else {
            [255, 232, 130]
        };
        put_wrapped(&mut img, ex, ey, Rgba([c[0], c[1], c[2], 255]));
        if rng.next_f32() > 0.65 {
            alpha_blend_wrapped(&mut img, ex + 1, ey - 1, c, 0.55);
        }
    }

    Ok(img)
}

fn build_far_layer(spec: &ParallaxSpec, seed: u64) -> Result<RgbaImage, WorldError> {
    let w = spec.width;
    let h = spec.height;
    let far_c = parse_hex_color(&spec.far_color)?;
    let far_hi = lerp_rgb(far_c, parse_hex_color(&spec.ember_color)?, 0.25);
    let glow_c = parse_hex_color(&spec.ember_color)?;
    let mut img = RgbaImage::new(w, h);

    // Horizon warm dragon-raid fire haze behind the mountains.
    for y in (h * 45 / 100)..h {
        let t = ((y as f32 / h as f32) - 0.45) / 0.55;
        let a = (t * t) * 0.34;
        for x in 0..w {
            alpha_blend_wrapped(&mut img, x as i32, y as i32, glow_c, a);
        }
    }

    // Jagged periodic mountain ridges.
    let base_y = (h as f32 * 0.72) as i32;
    let mut ridge_y = vec![base_y; w as usize];
    for x in 0..w {
        let u = x as f32 / w as f32;
        let m1 = fbm_periodic(Vec2::new(u * 6.0 + 0.4, 1.1), Vec2::new(6.0, 16.0));
        let m2 = fbm_periodic(Vec2::new(u * 14.0 + 2.3, 4.7), Vec2::new(14.0, 16.0));
        let h_off = ((m1 * 0.72 + m2 * 0.28) * h as f32 * 0.38) as i32;
        let top = (base_y - h_off).clamp(24, h as i32 - 12);
        ridge_y[x as usize] = top;
        for y in top..h as i32 {
            let c = if y < top + 2 {
                far_hi
            } else if y < top + 14 && (y - top) % 3 == 0 {
                scale_rgb(far_c, 1.12)
            } else {
                far_c
            };
            put_wrapped(&mut img, x as i32, y, Rgba([c[0], c[1], c[2], 255]));
        }
    }

    // Distant ruined gothic citadel & shattered cathedral spires along the ridge.
    let mut rng = Mulberry32::new(seed ^ 0x202);
    let sites = [(0.16, 68, 96), (0.47, 52, 82), (0.79, 86, 114)];
    for &(u_pos, cw, ch) in &sites {
        let cx = (u_pos * w as f32) as i32;
        let top = base_y - ch + 18;
        let solid = Rgba([far_c[0], far_c[1], far_c[2], 255]);
        let rim = Rgba([far_hi[0], far_hi[1], far_hi[2], 255]);
        // Main broken keep body.
        fill_rect_wrapped(&mut img, cx - cw / 2, top + 24, cw, h as i32 - top, solid);
        // Jagged dragon-blasted top notch.
        for dx in 0..cw {
            let tooth = ((dx / 6) % 2 == 0) as i32 * 6;
            let notch = if dx > cw / 3 && dx < cw * 2 / 3 {
                12 + (rng.next_f32() * 14.0) as i32
            } else {
                0
            };
            fill_rect_wrapped(
                &mut img,
                cx - cw / 2 + dx,
                top + 24 - tooth + notch,
                1,
                20,
                solid,
            );
            if notch == 0 {
                put_wrapped(&mut img, cx - cw / 2 + dx, top + 24 - tooth, rim);
            }
        }
        // Broken gothic spire on side.
        let sx = cx - cw / 2 + 12;
        let spire_h = ch / 2 + 20;
        for row in 0..spire_h {
            let sw = ((1.0 - row as f32 / spire_h as f32) * 18.0).max(1.0) as i32;
            fill_rect_wrapped(&mut img, sx - sw / 2, top + 26 - row, sw, 1, solid);
        }
        // Faint burning window slits.
        for wi in 0..4 {
            let wx = cx - cw / 2 + 10 + wi * (cw / 4);
            let wy = top + 44 + (wi % 2) * 14;
            if rng.next_f32() > 0.28 {
                fill_rect_wrapped(
                    &mut img,
                    wx,
                    wy,
                    3,
                    7,
                    Rgba([glow_c[0], glow_c[1], glow_c[2], 210]),
                );
            }
        }
    }

    Ok(img)
}

fn build_mid_layer(spec: &ParallaxSpec, seed: u64) -> Result<RgbaImage, WorldError> {
    let w = spec.width;
    let h = spec.height;
    let mid_c = parse_hex_color(&spec.mid_color)?;
    let mid_dark = scale_rgb(mid_c, 0.72);
    let mid_rim = lerp_rgb(mid_c, parse_hex_color(&spec.ember_color)?, 0.34);
    let ember_c = parse_hex_color(&spec.ember_color)?;
    let mut img = RgbaImage::new(w, h);
    let mut rng = Mulberry32::new(seed ^ 0x303);

    let ground_line = (h as f32 * 0.80) as i32;
    fill_rect_wrapped(
        &mut img,
        0,
        ground_line,
        w as i32,
        h as i32 - ground_line,
        Rgba([mid_dark[0], mid_dark[1], mid_dark[2], 255]),
    );

    // Rising diagonal smoke plumes across the ruined skyline.
    for _ in 0..6 {
        let sx = (rng.next_f32() * w as f32) as i32;
        let base_sy = ground_line - 36;
        for step in 0..90 {
            let t = step as f32 / 90.0;
            let px = sx + (t * 48.0 + (t * 8.0).sin() * 6.0) as i32;
            let py = base_sy - (t * 140.0) as i32;
            let rad = (5.0 + t * 18.0) as i32;
            let alpha = (1.0 - t) * 0.22;
            for dy in -rad..=rad {
                for dx in -rad..=rad {
                    if dx * dx + dy * dy <= rad * rad {
                        alpha_blend_wrapped(
                            &mut img,
                            px + dx,
                            py + dy,
                            scale_rgb(mid_c, 0.65),
                            alpha,
                        );
                    }
                }
            }
        }
    }

    // Charred medieval town skyline: gable houses, broken watchtowers, cracked arches.
    let solid = Rgba([mid_c[0], mid_c[1], mid_c[2], 255]);
    let dark = Rgba([mid_dark[0], mid_dark[1], mid_dark[2], 255]);
    let rim = Rgba([mid_rim[0], mid_rim[1], mid_rim[2], 255]);
    let mut cursor = 0i32;
    while cursor < w as i32 {
        let bw = 28 + (rng.next_f32() * 34.0) as i32;
        let bh = 38 + (rng.next_f32() * 62.0) as i32;
        let top = ground_line - bh;
        let kind = (rng.next_f32() * 4.0) as u32;

        match kind {
            0 | 1 => {
                // Ruined gable medieval house with collapsed corner.
                fill_rect_wrapped(&mut img, cursor, top, bw, bh, solid);
                let roof_h = 16 + (rng.next_f32() * 14.0) as i32;
                let collapse = rng.next_f32() > 0.35;
                for row in 0..roof_h {
                    let rw = ((1.0 - row as f32 / roof_h as f32) * (bw + 6) as f32) as i32;
                    let rx = cursor + (bw - rw) / 2;
                    let span = if collapse && row > roof_h / 2 {
                        (rw / 2).max(1)
                    } else {
                        rw
                    };
                    fill_rect_wrapped(&mut img, rx, top - row, span, 1, dark);
                    put_wrapped(&mut img, rx, top - row, rim);
                }
                // Warm flickering hearth windows.
                let cols = (bw / 14).max(1);
                for wc in 0..cols {
                    let wx = cursor + 6 + wc * 13;
                    let wy = top + 12 + ((rng.next_f32() * 16.0) as i32);
                    if wx + 5 < cursor + bw && rng.next_f32() > 0.25 {
                        fill_rect_wrapped(
                            &mut img,
                            wx,
                            wy,
                            5,
                            8,
                            Rgba([ember_c[0], ember_c[1], ember_c[2], 235]),
                        );
                        fill_rect_wrapped(
                            &mut img,
                            wx + 1,
                            wy + 2,
                            3,
                            4,
                            Rgba([255, 224, 128, 220]),
                        );
                    }
                }
            }
            2 => {
                // Dragon-slashed watchtower.
                let th = bh + 34;
                let ttop = ground_line - th;
                fill_rect_wrapped(&mut img, cursor, ttop, bw.min(34), th, solid);
                let tw = bw.min(34);
                // Diagonal bite/claw slash cutting off upper corner.
                for dy in 0..24 {
                    for dx in 0..tw {
                        if dx + dy > tw + 6 {
                            put_wrapped(&mut img, cursor + dx, ttop + dy, Rgba([0, 0, 0, 0]));
                        }
                    }
                }
                // Battlement teeth on surviving side.
                for dx in (0..tw / 2).step_by(6) {
                    fill_rect_wrapped(&mut img, cursor + dx, ttop - 6, 4, 6, rim);
                }
                fill_rect_wrapped(
                    &mut img,
                    cursor + tw / 2 - 2,
                    ttop + 32,
                    4,
                    11,
                    Rgba([ember_c[0], ember_c[1], ember_c[2], 230]),
                );
            }
            _ => {
                // Broken stone aqueduct arch connecting town blocks.
                let arch_y = ground_line - 36;
                fill_rect_wrapped(&mut img, cursor, arch_y, bw, 8, solid);
                fill_rect_wrapped(&mut img, cursor, arch_y, 6, 36, solid);
                fill_rect_wrapped(&mut img, cursor + bw - 6, arch_y + 8, 6, 28, dark);
                fill_rect_wrapped(&mut img, cursor, arch_y, bw, 1, rim);
            }
        }
        cursor += bw + 4 + (rng.next_f32() * 14.0) as i32;
    }

    Ok(img)
}

fn build_near_layer(spec: &ParallaxSpec, seed: u64) -> Result<RgbaImage, WorldError> {
    let w = spec.width;
    let h = spec.height;
    let near_c = parse_hex_color(&spec.near_color)?;
    let near_hi = lerp_rgb(near_c, parse_hex_color(&spec.ember_color)?, 0.20);
    let ember_c = parse_hex_color(&spec.ember_color)?;
    let mut img = RgbaImage::new(w, h);
    let mut rng = Mulberry32::new(seed ^ 0x404);

    let ground_y = (h as f32 * 0.85) as i32;
    let solid = Rgba([near_c[0], near_c[1], near_c[2], 255]);
    let rim = Rgba([near_hi[0], near_hi[1], near_hi[2], 255]);

    // Low crumbled stone walls & jagged rubble mounds.
    for x in 0..w as i32 {
        let u = x as f32 / w as f32;
        let bump = fbm_periodic(Vec2::new(u * 20.0, 2.3), Vec2::new(20.0, 16.0));
        let top = ground_y - (bump * 16.0) as i32;
        for y in top..h as i32 {
            put_wrapped(&mut img, x, y, if y == top { rim } else { solid });
        }
    }

    // Gnarled charred dead trees & broken banner poles.
    for i in 0..7 {
        let tx = ((i as f32 + rng.range(0.15, 0.85)) / 7.0 * w as f32) as i32;
        if i % 3 == 1 {
            // Broken medieval banner pole with tattered rag.
            let pole_h = 54 + (rng.next_f32() * 28.0) as i32;
            fill_rect_wrapped(&mut img, tx, ground_y - pole_h, 3, pole_h + 4, solid);
            fill_rect_wrapped(&mut img, tx - 8, ground_y - pole_h + 6, 18, 2, rim);
            let rag_c = Rgba([96, 28, 36, 240]);
            for dy in 0..22 {
                let rw = 10 - (dy / 4);
                let sway = (dy as f32 * 0.25).sin() as i32;
                fill_rect_wrapped(
                    &mut img,
                    tx - 3 + sway,
                    ground_y - pole_h + 8 + dy,
                    rw,
                    1,
                    rag_c,
                );
            }
        } else {
            // Charred dead tree trunk + crooked branching limbs.
            let th = 68 + (rng.next_f32() * 54.0) as i32;
            let lean = rng.range(-12.0, 12.0) as i32;
            draw_line_wrapped(
                &mut img,
                tx,
                ground_y + 4,
                tx + lean,
                ground_y - th,
                5,
                solid,
            );
            draw_line_wrapped(
                &mut img,
                tx + lean,
                ground_y - th,
                tx + lean - 22,
                ground_y - th - 26,
                2,
                solid,
            );
            draw_line_wrapped(
                &mut img,
                tx + lean,
                ground_y - th + 10,
                tx + lean + 26,
                ground_y - th - 22,
                2,
                solid,
            );
            draw_line_wrapped(
                &mut img,
                tx + lean / 2,
                ground_y - th / 2,
                tx + lean / 2 - 20,
                ground_y - th / 2 - 22,
                2,
                solid,
            );
            draw_line_wrapped(
                &mut img,
                tx + lean / 2,
                ground_y - th * 2 / 3,
                tx + lean / 2 + 18,
                ground_y - th * 2 / 3 - 18,
                2,
                rim,
            );
        }
    }

    // Drifting low warm ash haze right above the platformer street.
    for y in (ground_y - 26)..ground_y {
        let t = (y - (ground_y - 26)) as f32 / 26.0;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let n = vn(
                Vec2::new(u * 12.0 + 0.5, y as f32 * 0.12),
                Vec2::new(12.0, 32.0),
            );
            if n > 0.35 {
                alpha_blend_wrapped(&mut img, x as i32, y, ember_c, t * (n - 0.35) * 0.28);
            }
        }
    }

    Ok(img)
}

pub fn generate_parallax_layers(
    spec: &ParallaxSpec,
    seed: u64,
) -> Result<ParallaxLayers, WorldError> {
    Ok(ParallaxLayers {
        sky: build_sky_layer(spec, seed)?,
        far: build_far_layer(spec, seed)?,
        mid: build_mid_layer(spec, seed)?,
        near: build_near_layer(spec, seed)?,
    })
}
