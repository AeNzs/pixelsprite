use glam::Vec2;
use image::{Rgba, RgbaImage};
use pixelsprite_core::parse_hex_color;
use pixelsprite_vfx::noise::vn;
use serde::{Deserialize, Serialize};

use crate::spec::{TilesetSpec, WorldError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TileMeta {
    pub index: usize,
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub collision: String,
}

pub struct GeneratedTileset {
    pub image: RgbaImage,
    pub tiles: Vec<TileMeta>,
}

const TILE_DEFS: [(&str, &str); 24] = [
    ("top_left", "solid"),
    ("top_mid", "solid"),
    ("top_right", "solid"),
    ("top_single", "solid"),
    ("mid_left", "solid"),
    ("mid_fill", "solid"),
    ("mid_right", "solid"),
    ("pillar_mid", "solid"),
    ("bot_left", "solid"),
    ("bot_mid", "solid"),
    ("bot_right", "solid"),
    ("bot_single", "solid"),
    ("inner_corner_l", "solid"),
    ("inner_corner_r", "solid"),
    ("magma_crack", "hazard"),
    ("summon_rune_floor", "solid"),
    ("bridge_left", "one_way"),
    ("bridge_mid", "one_way"),
    ("bridge_right", "one_way"),
    ("ladder_top", "climbable"),
    ("ladder_mid", "climbable"),
    ("rubble_a", "decor"),
    ("rubble_b", "decor"),
    ("ember_pit", "hazard"),
];

fn cobblestone_color(x: u32, y: u32, ts: u32, ramp: [[u8; 3]; 3]) -> Rgba<u8> {
    let row_h = (ts / 4).max(4);
    let brick_w = (ts / 2).max(8);
    let row = y / row_h;
    let shift = if row % 2 == 1 { brick_w / 2 } else { 0 };
    let bx = (x + shift) % brick_w;
    let by = y % row_h;

    if by == 0 || bx == 0 {
        return Rgba([ramp[0][0], ramp[0][1], ramp[0][2], 255]);
    }
    let n = vn(
        Vec2::new(x as f32 / ts as f32 * 8.0, y as f32 / ts as f32 * 8.0),
        Vec2::splat(8.0),
    );
    let c = if by == 1 && n > 0.28 {
        ramp[2]
    } else if by >= row_h - 1 || n < 0.12 {
        ramp[0]
    } else {
        ramp[1]
    };
    Rgba([c[0], c[1], c[2], 255])
}

struct TileEdges {
    top: bool,
    bot: bool,
    left: bool,
    right: bool,
}

fn fill_solid_tile(
    img: &mut RgbaImage,
    ox: u32,
    oy: u32,
    ts: u32,
    stone: [[u8; 3]; 3],
    top: [[u8; 3]; 3],
    edges: TileEdges,
) {
    let border = Rgba([18, 16, 22, 255]);
    for ly in 0..ts {
        for lx in 0..ts {
            let mut c = cobblestone_color(lx, ly, ts, stone);
            if edges.top && ly < (ts / 4).max(6) {
                let n = vn(
                    Vec2::new(lx as f32 * 0.4, ly as f32 * 0.5),
                    Vec2::splat(16.0),
                );
                let tc = if ly < 2 {
                    top[2]
                } else if ly < 4 || n > 0.45 {
                    top[1]
                } else {
                    top[0]
                };
                c = Rgba([tc[0], tc[1], tc[2], 255]);
            }
            if (edges.top && ly == 0)
                || (edges.bot && ly == ts - 1)
                || (edges.left && lx == 0)
                || (edges.right && lx == ts - 1)
            {
                c = border;
            }
            img.put_pixel(ox + lx, oy + ly, c);
        }
    }
}

pub fn generate_tileset(spec: &TilesetSpec) -> Result<GeneratedTileset, WorldError> {
    let ts = spec.tile_size;
    let cols = 8u32;
    let rows = 3u32;
    let mut img = RgbaImage::new(cols * ts, rows * ts);

    let top = [
        parse_hex_color(&spec.top_ramp[0])?,
        parse_hex_color(&spec.top_ramp[1])?,
        parse_hex_color(&spec.top_ramp[2])?,
    ];
    let stone = [
        parse_hex_color(&spec.stone_ramp[0])?,
        parse_hex_color(&spec.stone_ramp[1])?,
        parse_hex_color(&spec.stone_ramp[2])?,
    ];
    let wood = [
        parse_hex_color(&spec.wood_ramp[0])?,
        parse_hex_color(&spec.wood_ramp[1])?,
        parse_hex_color(&spec.wood_ramp[2])?,
    ];
    let ember = parse_hex_color(&spec.emissive_color)?;
    let summon = parse_hex_color(&spec.summon_color)?;
    let outline = Rgba([18, 16, 22, 255]);

    let mut tiles = Vec::with_capacity(TILE_DEFS.len());
    for (idx, &(name, collision)) in TILE_DEFS.iter().enumerate() {
        let col = idx as u32 % cols;
        let row = idx as u32 / cols;
        let ox = col * ts;
        let oy = row * ts;

        let e = |top, bot, left, right| TileEdges {
            top,
            bot,
            left,
            right,
        };
        match idx {
            0 => fill_solid_tile(
                &mut img,
                ox,
                oy,
                ts,
                stone,
                top,
                e(true, false, true, false),
            ),
            1 => fill_solid_tile(
                &mut img,
                ox,
                oy,
                ts,
                stone,
                top,
                e(true, false, false, false),
            ),
            2 => fill_solid_tile(
                &mut img,
                ox,
                oy,
                ts,
                stone,
                top,
                e(true, false, false, true),
            ),
            3 => fill_solid_tile(&mut img, ox, oy, ts, stone, top, e(true, false, true, true)),
            4 => fill_solid_tile(
                &mut img,
                ox,
                oy,
                ts,
                stone,
                top,
                e(false, false, true, false),
            ),
            5 => fill_solid_tile(
                &mut img,
                ox,
                oy,
                ts,
                stone,
                top,
                e(false, false, false, false),
            ),
            6 => fill_solid_tile(
                &mut img,
                ox,
                oy,
                ts,
                stone,
                top,
                e(false, false, false, true),
            ),
            7 => fill_solid_tile(
                &mut img,
                ox,
                oy,
                ts,
                stone,
                top,
                e(false, false, true, true),
            ),
            8 => fill_solid_tile(
                &mut img,
                ox,
                oy,
                ts,
                stone,
                top,
                e(false, true, true, false),
            ),
            9 => fill_solid_tile(
                &mut img,
                ox,
                oy,
                ts,
                stone,
                top,
                e(false, true, false, false),
            ),
            10 => fill_solid_tile(
                &mut img,
                ox,
                oy,
                ts,
                stone,
                top,
                e(false, true, false, true),
            ),
            11 => fill_solid_tile(&mut img, ox, oy, ts, stone, top, e(false, true, true, true)),
            12 | 13 => {
                fill_solid_tile(
                    &mut img,
                    ox,
                    oy,
                    ts,
                    stone,
                    top,
                    e(false, false, false, false),
                );
                let cx = if idx == 12 { 0 } else { ts - 1 };
                for ly in 0..(ts / 3) {
                    for lx in 0..(ts / 3) {
                        let px = if idx == 12 { lx } else { ts - 1 - lx };
                        img.put_pixel(
                            ox + px,
                            oy + ly,
                            if lx == ts / 3 - 1 || ly == ts / 3 - 1 || px == cx {
                                outline
                            } else {
                                Rgba([top[2][0], top[2][1], top[2][2], 255])
                            },
                        );
                    }
                }
            }
            14 => {
                // Magma-cracked street tile.
                fill_solid_tile(
                    &mut img,
                    ox,
                    oy,
                    ts,
                    stone,
                    top,
                    e(true, false, false, false),
                );
                for ly in 2..ts {
                    let wave = ((ly as f32 * 0.45).sin() * 4.0) as i32;
                    let lx = (ts as i32 / 2 + wave).clamp(2, ts as i32 - 3) as u32;
                    img.put_pixel(ox + lx, oy + ly, Rgba([ember[0], ember[1], ember[2], 255]));
                    img.put_pixel(ox + lx - 1, oy + ly, Rgba([255, 224, 120, 255]));
                }
            }
            15 => {
                // Glowing Monster Summon Array floor tile: arcane violet runes etched across
                // the top curb and seeping down through brick mortar cracks.
                fill_solid_tile(
                    &mut img,
                    ox,
                    oy,
                    ts,
                    stone,
                    top,
                    e(true, false, false, false),
                );
                let glow_hi = Rgba([255, 196, 255, 255]);
                let glow = Rgba([summon[0], summon[1], summon[2], 255]);
                for lx in 2..(ts - 2) {
                    if (lx / 3) % 2 == 0 {
                        img.put_pixel(ox + lx, oy + 2, glow);
                        img.put_pixel(ox + lx, oy + 3, glow_hi);
                    } else if lx % 2 == 0 {
                        img.put_pixel(ox + lx, oy + 3, glow);
                    }
                }
                for fx in [ts / 4, ts * 3 / 4] {
                    for ly in 4..(ts - 6) {
                        if (ly / 2) % 2 == 0 {
                            img.put_pixel(ox + fx, oy + ly, glow);
                        }
                    }
                }
                let row_y = ts / 2;
                for lx in 4..(ts - 4) {
                    if lx % 4 < 2 {
                        img.put_pixel(ox + lx, oy + row_y, glow);
                    }
                }
            }
            16..=18 => {
                // Charred timber one-way platform bridge.
                let ph = (ts / 4).max(7);
                for ly in 0..ph {
                    for lx in 0..ts {
                        let edge = ly == 0
                            || ly == ph - 1
                            || (idx == 16 && lx == 0)
                            || (idx == 18 && lx == ts - 1);
                        let c = if edge {
                            outline
                        } else if ly == 1 {
                            Rgba([wood[2][0], wood[2][1], wood[2][2], 255])
                        } else if ly == ph - 2 {
                            Rgba([wood[0][0], wood[0][1], wood[0][2], 255])
                        } else {
                            Rgba([wood[1][0], wood[1][1], wood[1][2], 255])
                        };
                        img.put_pixel(ox + lx, oy + ly, c);
                    }
                }
                // Iron brackets.
                let nail_x = ts / 4;
                if ph > 4 {
                    img.put_pixel(ox + nail_x, oy + ph / 2, Rgba([180, 175, 190, 255]));
                    img.put_pixel(ox + ts - nail_x, oy + ph / 2, Rgba([180, 175, 190, 255]));
                }
            }
            19 | 20 => {
                // Wooden medieval ladder.
                let r1 = ts / 5;
                let r2 = ts - ts / 5 - 3;
                for ly in 0..ts {
                    for dx in 0..3 {
                        img.put_pixel(
                            ox + r1 + dx,
                            oy + ly,
                            Rgba([wood[1][0], wood[1][1], wood[1][2], 255]),
                        );
                        img.put_pixel(
                            ox + r2 + dx,
                            oy + ly,
                            Rgba([wood[1][0], wood[1][1], wood[1][2], 255]),
                        );
                    }
                    if ly % (ts / 4).max(6) < 3 && (idx == 20 || ly >= 3) {
                        for lx in r1..=(r2 + 2) {
                            img.put_pixel(
                                ox + lx,
                                oy + ly,
                                Rgba([wood[2][0], wood[2][1], wood[2][2], 255]),
                            );
                        }
                    }
                }
            }
            21 | 22 => {
                // Stone rubble props sitting flush on tile bottom.
                let mound = if idx == 21 { 12 } else { 16 };
                for ly in (ts - mound)..ts {
                    let t = (ts - ly) as f32 / mound as f32;
                    let half = ((1.0 - t * 0.85) * ts as f32 * 0.44) as u32;
                    let cx = ts / 2;
                    for lx in cx.saturating_sub(half)..(cx + half).min(ts) {
                        let c = if ly == ts - mound || lx == cx.saturating_sub(half) {
                            outline
                        } else if t > 0.55 {
                            Rgba([stone[2][0], stone[2][1], stone[2][2], 255])
                        } else {
                            Rgba([stone[1][0], stone[1][1], stone[1][2], 255])
                        };
                        img.put_pixel(ox + lx, oy + ly, c);
                    }
                }
            }
            _ => {
                // Glowing ember pit hazard.
                for ly in (ts / 2)..ts {
                    for lx in 0..ts {
                        let n = vn(
                            Vec2::new(lx as f32 * 0.4, ly as f32 * 0.4),
                            Vec2::splat(16.0),
                        );
                        let c = if ly < ts / 2 + 3 && n > 0.3 {
                            Rgba([255, 224, 120, 255])
                        } else if n > 0.45 {
                            Rgba([ember[0], ember[1], ember[2], 255])
                        } else {
                            Rgba([stone[0][0], stone[0][1], stone[0][2], 255])
                        };
                        img.put_pixel(ox + lx, oy + ly, c);
                    }
                }
            }
        }

        tiles.push(TileMeta {
            index: idx,
            name: name.to_string(),
            x: ox,
            y: oy,
            w: ts,
            h: ts,
            collision: collision.to_string(),
        });
    }

    Ok(GeneratedTileset { image: img, tiles })
}
