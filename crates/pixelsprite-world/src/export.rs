use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use image::{Rgba, RgbaImage};
use pixelsprite_core::{GENERATOR_VERSION, PIPELINE_REV};
use serde::{Deserialize, Serialize};

use crate::building::{render_building, BuildingRenderResult};
use crate::parallax::generate_parallax_layers;
use crate::spec::{validate_world_spec, WorldError, WorldSpec};
use crate::tileset::generate_tileset;

static WORLD_STAGE_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldValidationReport {
    pub ok: bool,
    pub width: u32,
    pub height: u32,
    pub parallax_layers: usize,
    pub tile_count: usize,
    pub building_count: usize,
    pub duration_ms: u64,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct WorldExportResult {
    pub output_dir: PathBuf,
    pub metadata_path: PathBuf,
    pub validation: WorldValidationReport,
}

fn encode_rgba_png(img: &RgbaImage) -> Result<Vec<u8>, WorldError> {
    let mut bytes = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut bytes);
    img.write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|e| WorldError::Image(e.to_string()))?;
    Ok(bytes)
}

fn blit_alpha(dst: &mut RgbaImage, src: &RgbaImage, ox: i32, oy: i32) {
    let dw = dst.width() as i32;
    let dh = dst.height() as i32;
    for sy in 0..src.height() as i32 {
        let dy = oy + sy;
        if dy < 0 || dy >= dh {
            continue;
        }
        for sx in 0..src.width() as i32 {
            let dx = ox + sx;
            if dx < 0 || dx >= dw {
                continue;
            }
            let sp = src.get_pixel(sx as u32, sy as u32);
            if sp[3] == 0 {
                continue;
            }
            if sp[3] == 255 {
                dst.put_pixel(dx as u32, dy as u32, *sp);
                continue;
            }
            let dp = dst.get_pixel(dx as u32, dy as u32);
            let sa = sp[3] as f32 / 255.0;
            let da = dp[3] as f32 / 255.0;
            let oa = sa + da * (1.0 - sa);
            if oa <= 1e-4 {
                continue;
            }
            let r = (sp[0] as f32 * sa + dp[0] as f32 * da * (1.0 - sa)) / oa;
            let g = (sp[1] as f32 * sa + dp[1] as f32 * da * (1.0 - sa)) / oa;
            let b = (sp[2] as f32 * sa + dp[2] as f32 * da * (1.0 - sa)) / oa;
            dst.put_pixel(
                dx as u32,
                dy as u32,
                Rgba([
                    r.round().clamp(0.0, 255.0) as u8,
                    g.round().clamp(0.0, 255.0) as u8,
                    b.round().clamp(0.0, 255.0) as u8,
                    (oa * 255.0).round().clamp(0.0, 255.0) as u8,
                ]),
            );
        }
    }
}

fn blit_tile(dst: &mut RgbaImage, tileset: &RgbaImage, ts: u32, tile_idx: u32, ox: i32, oy: i32) {
    let cols = tileset.width() / ts;
    let tx = (tile_idx % cols) * ts;
    let ty = (tile_idx / cols) * ts;
    let dw = dst.width() as i32;
    let dh = dst.height() as i32;
    for ly in 0..ts as i32 {
        let dy = oy + ly;
        if dy < 0 || dy >= dh {
            continue;
        }
        for lx in 0..ts as i32 {
            let dx = ox + lx;
            if dx < 0 || dx >= dw {
                continue;
            }
            let p = tileset.get_pixel(tx + lx as u32, ty + ly as u32);
            if p[3] > 0 {
                dst.put_pixel(dx as u32, dy as u32, *p);
            }
        }
    }
}

fn compose_review_scene(
    spec: &WorldSpec,
    sky: &RgbaImage,
    far: &RgbaImage,
    mid: &RgbaImage,
    near: &RgbaImage,
    tileset: &RgbaImage,
    buildings: &BTreeMap<String, BuildingRenderResult>,
) -> RgbaImage {
    let w = spec.parallax.width;
    let h = spec.parallax.height;
    let ts = spec.tileset.tile_size;
    let mut scene = sky.clone();
    blit_alpha(&mut scene, far, 0, 0);
    blit_alpha(&mut scene, mid, 0, 0);
    blit_alpha(&mut scene, near, 0, 0);

    // Lay 2 rows of 32x32 platformer street ground along the bottom edge.
    let ground_top_y = h as i32 - (ts as i32 * 2);
    let n_cols = w.div_ceil(ts);
    for col in 0..n_cols {
        let top_tile = match col {
            5 | 14 => 14, // magma_crack
            8..=10 => 15, // summon_rune_floor under central altar
            _ => 1,       // top_mid cobblestone
        };
        blit_tile(
            &mut scene,
            tileset,
            ts,
            top_tile,
            (col * ts) as i32,
            ground_top_y,
        );
        blit_tile(
            &mut scene,
            tileset,
            ts,
            5,
            (col * ts) as i32,
            ground_top_y + ts as i32,
        );
    }

    // Add elevated broken timber bridge platform above left courtyard (clear of tavern window).
    let plat_y = ground_top_y - ts as i32 * 4;
    blit_tile(&mut scene, tileset, ts, 16, ts as i32 * 5, plat_y);
    blit_tile(&mut scene, tileset, ts, 17, ts as i32 * 6, plat_y);
    blit_tile(&mut scene, tileset, ts, 18, ts as i32 * 7, plat_y);
    blit_tile(
        &mut scene,
        tileset,
        ts,
        19,
        ts as i32 * 7,
        plat_y + ts as i32,
    );
    blit_tile(
        &mut scene,
        tileset,
        ts,
        20,
        ts as i32 * 7,
        plat_y + ts as i32 * 2,
    );
    blit_tile(
        &mut scene,
        tileset,
        ts,
        20,
        ts as i32 * 7,
        plat_y + ts as i32 * 3,
    );

    // Place all ruined buildings & summon array flush on the street.
    for placement in &spec.scene_layout {
        if let Some(b) = buildings.get(&placement.building_id) {
            let oy = ground_top_y - b.ground_y as i32 - 1 + placement.y_offset_px;
            blit_alpha(&mut scene, &b.first_frame, placement.x_px, oy);
        }
    }

    scene
}

fn render_world_preview_html(spec: &WorldSpec, buildings_json: &str) -> String {
    let w = spec.parallax.width;
    let h = spec.parallax.height;
    let ts = spec.tileset.tile_size;
    let title = if spec.title.is_empty() {
        &spec.id
    } else {
        &spec.title
    };
    let layout_json =
        serde_json::to_string(&spec.scene_layout).unwrap_or_else(|_| "[]".to_string());
    let layout_esc = layout_json.replace("</", "<\\/");
    let bld_esc = buildings_json.replace("</", "<\\/");

    format!(
        r#"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<title>{title} — 16:9 World Preview</title>
<style>
  :root {{ --bg:#0e0c14; --panel:#171520; --border:#2e283b; --text:#f0ecf7; --muted:#9e95b0; --accent:#e8834a; }}
  * {{ box-sizing:border-box; }}
  body {{ margin:0; padding:18px 20px 32px; font-family:system-ui,sans-serif; background:var(--bg); color:var(--text); }}
  .wrap {{ max-width:1320px; margin:0 auto; }}
  h1 {{ margin:0 0 6px; font-size:22px; }}
  .sub {{ font-size:12px; color:var(--muted); margin-bottom:12px; }}
  .toolbar {{ background:var(--panel); border:1px solid var(--border); border-radius:10px; padding:10px 14px; display:flex; flex-wrap:wrap; gap:12px; align-items:center; margin-bottom:14px; }}
  button, select {{ background:#0f0d16; color:var(--text); border:1px solid var(--border); border-radius:6px; padding:6px 10px; font-size:13px; cursor:pointer; }}
  button.primary {{ background:#e8834a; color:#18121a; border-color:#e8834a; font-weight:700; }}
  label {{ font-size:12px; color:var(--muted); display:inline-flex; align-items:center; gap:5px; }}
  .stage-wrap {{ background:#09070d; border:1px solid var(--border); border-radius:10px; padding:12px; display:flex; justify-content:center; overflow:auto; }}
  canvas {{ image-rendering:pixelated; image-rendering:crisp-edges; background:#140e18; width:100%; max-width:1280px; aspect-ratio:16 / 9; height:auto; }}
  .strip {{ margin-top:16px; background:var(--panel); border:1px solid var(--border); border-radius:10px; padding:12px 14px; }}
  .strip img {{ image-rendering:pixelated; width:512px; max-width:100%; border:1px solid var(--border); border-radius:4px; background:#09070d; }}
</style>
</head>
<body>
<div class="wrap">
  <h1>{title}</h1>
  <div class="sub">HD 16:9 ({w}×{h}, exact 3× ke 1080p) · Tileset {ts}×{ts} (24 tile) · 4 Layer Parallax Seamless · Monster Summon Array & Bangunan 3D</div>
  <div class="toolbar">
    <button id="playBtn" class="primary" type="button">Jeda</button>
    <label>Kecepatan <input id="speed" type="range" min="0" max="120" value="32"></label>
    <label><input id="lSky" type="checkbox" checked>Sky</label>
    <label><input id="lFar" type="checkbox" checked>Far</label>
    <label><input id="lMid" type="checkbox" checked>Mid</label>
    <label><input id="lNear" type="checkbox" checked>Near</label>
    <label><input id="lTile" type="checkbox" checked>Tileset</label>
    <label><input id="lBld" type="checkbox" checked>Bangunan</label>
  </div>
  <div class="stage-wrap">
    <canvas id="cv" width="{w}" height="{h}"></canvas>
  </div>
  <div class="strip">
    <div style="font-size:12px;color:var(--muted);margin-bottom:8px;">Tileset {ts}×{ts} (8×3 = 24 tile: cobblestone, magma crack, summon rune floor, bridge, ladder, rubble, ember pit)</div>
    <img src="tileset/tileset.png" alt="tileset">
  </div>
</div>
<script>
const W = {w}, H = {h}, TS = {ts};
const LAYOUT = {layout_esc};
const BUILDINGS = {bld_esc};
const cv = document.getElementById("cv");
const ctx = cv.getContext("2d");
const load = (src) => {{ const im = new Image(); im.src = src; return im; }};
const sky = load("parallax/layer_0_sky.png");
const far = load("parallax/layer_1_far.png");
const mid = load("parallax/layer_2_mid.png");
const near = load("parallax/layer_3_near.png");
const tileset = load("tileset/tileset.png");
const bImgs = new Map();
for (const b of BUILDINGS) bImgs.set(b.id, {{ meta: b, img: load("buildings/" + b.id + "/atlas.png") }});

let playing = true, scroll = 0, last = performance.now(), animTick = 0;
const speedEl = document.getElementById("speed");
const playBtn = document.getElementById("playBtn");
playBtn.onclick = () => {{ playing = !playing; playBtn.textContent = playing ? "Jeda" : "Putar"; }};

function drawTiled(im, offX) {{
  if (!im.complete || !im.naturalWidth) return;
  const x = -((offX % W) + W) % W;
  ctx.drawImage(im, Math.floor(x), 0);
  ctx.drawImage(im, Math.floor(x + W), 0);
}}

function drawTile(idx, dx, dy) {{
  if (!tileset.complete || !tileset.naturalWidth) return;
  const cols = tileset.width / TS;
  const sx = (idx % cols) * TS, sy = Math.floor(idx / cols) * TS;
  ctx.drawImage(tileset, sx, sy, TS, TS, Math.floor(dx), Math.floor(dy), TS, TS);
}}

function tick(now) {{
  const dt = Math.min(0.05, (now - last) / 1000);
  last = now;
  if (playing) {{
    scroll += dt * Number(speedEl.value);
    animTick += dt * 5;
  }}
  ctx.imageSmoothingEnabled = false;
  ctx.clearRect(0, 0, W, H);
  if (document.getElementById("lSky").checked) drawTiled(sky, scroll * 0.08);
  if (document.getElementById("lFar").checked) drawTiled(far, scroll * 0.22);
  if (document.getElementById("lMid").checked) drawTiled(mid, scroll * 0.50);
  if (document.getElementById("lNear").checked) drawTiled(near, scroll * 0.80);

  const groundY = H - TS * 2;
  if (document.getElementById("lTile").checked) {{
    const cols = Math.ceil(W / TS) + 1;
    const baseCol = Math.floor(scroll / TS);
    const subX = -(scroll % TS);
    for (let i = 0; i < cols; i++) {{
      const wc = ((baseCol + i) % 20 + 20) % 20;
      const topTile = (wc === 5 || wc === 14) ? 14 : ((wc >= 8 && wc <= 10) ? 15 : 1);
      drawTile(topTile, subX + i * TS, groundY);
      drawTile(5, subX + i * TS, groundY + TS);
    }}
  }}
  if (document.getElementById("lBld").checked) {{
    const shift = ((scroll % W) + W) % W;
    for (const copy of [0, W, -W]) {{
      for (const p of LAYOUT) {{
        const entry = bImgs.get(p.building_id);
        if (!entry || !entry.img.complete || !entry.img.naturalWidth) continue;
        const m = entry.meta;
        const fi = Math.floor(animTick) % Math.max(1, m.frames);
        const dx = p.x_px - shift + copy;
        const dy = groundY - m.ground_y - 1 + (p.y_offset_px || 0);
        if (dx + m.size < 0 || dx > W) continue;
        ctx.drawImage(entry.img, fi * m.size, 0, m.size, m.size, Math.floor(dx), Math.floor(dy), m.size, m.size);
      }}
    }}
  }}
  requestAnimationFrame(tick);
}}
requestAnimationFrame(tick);
</script>
</body>
</html>
"#
    )
}

fn replace_dir_atomic(stage: &Path, target: &Path) -> Result<(), WorldError> {
    if target.exists() {
        let backup = target.with_extension("old_world_tmp");
        let _ = fs::remove_dir_all(&backup);
        fs::rename(target, &backup)?;
        match fs::rename(stage, target) {
            Ok(()) => {
                let _ = fs::remove_dir_all(&backup);
            }
            Err(err) => {
                let _ = fs::rename(&backup, target);
                return Err(WorldError::Io(err));
            }
        }
    } else {
        fs::rename(stage, target)?;
    }
    Ok(())
}

pub fn render_and_export_world(
    spec: &WorldSpec,
    out_dir: &Path,
) -> Result<WorldExportResult, WorldError> {
    let start = Instant::now();
    validate_world_spec(spec)?;

    let parallax = generate_parallax_layers(&spec.parallax, spec.seed)?;
    let tileset = generate_tileset(&spec.tileset)?;

    let mut rendered_buildings = BTreeMap::new();
    let mut bld_meta_list = Vec::with_capacity(spec.buildings.len());
    for b_spec in &spec.buildings {
        let res = render_building(b_spec)?;
        bld_meta_list.push(serde_json::json!({
            "id": res.id,
            "title": if b_spec.title.is_empty() { &res.id } else { &b_spec.title },
            "size": res.size,
            "frames": res.frames,
            "palette_colors": res.palette_colors,
            "ground_y": res.ground_y,
            "platform_tops": res.platform_tops,
            "door_rect": res.door_rect
        }));
        rendered_buildings.insert(res.id.clone(), res);
    }

    let review_img = compose_review_scene(
        spec,
        &parallax.sky,
        &parallax.far,
        &parallax.mid,
        &parallax.near,
        &tileset.image,
        &rendered_buildings,
    );

    let abs_out = if out_dir.is_absolute() {
        out_dir.to_path_buf()
    } else {
        std::env::current_dir()?.join(out_dir)
    };
    let parent = abs_out.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let seq = WORLD_STAGE_SEQ.fetch_add(1, Ordering::Relaxed);
    let stage = parent.join(format!(".world_stage_{}_{}", std::process::id(), seq));
    let _ = fs::remove_dir_all(&stage);

    let parallax_dir = stage.join("parallax");
    let tileset_dir = stage.join("tileset");
    let buildings_dir = stage.join("buildings");
    fs::create_dir_all(&parallax_dir)?;
    fs::create_dir_all(&tileset_dir)?;
    fs::create_dir_all(&buildings_dir)?;

    fs::write(
        parallax_dir.join("layer_0_sky.png"),
        encode_rgba_png(&parallax.sky)?,
    )?;
    fs::write(
        parallax_dir.join("layer_1_far.png"),
        encode_rgba_png(&parallax.far)?,
    )?;
    fs::write(
        parallax_dir.join("layer_2_mid.png"),
        encode_rgba_png(&parallax.mid)?,
    )?;
    fs::write(
        parallax_dir.join("layer_3_near.png"),
        encode_rgba_png(&parallax.near)?,
    )?;

    fs::write(
        tileset_dir.join("tileset.png"),
        encode_rgba_png(&tileset.image)?,
    )?;
    let tileset_json = serde_json::json!({
        "tile_size": spec.tileset.tile_size,
        "columns": 8,
        "rows": 3,
        "tiles": tileset.tiles
    });
    fs::write(
        tileset_dir.join("tileset.json"),
        serde_json::to_string_pretty(&tileset_json)?,
    )?;

    for (id, b) in &rendered_buildings {
        let bdir = buildings_dir.join(id);
        fs::create_dir_all(&bdir)?;
        fs::write(bdir.join("atlas.png"), encode_rgba_png(&b.atlas)?)?;
        let bmeta = serde_json::json!({
            "id": b.id,
            "sprite_size": { "w": b.size, "h": b.size },
            "frames": b.frames,
            "palette_colors": b.palette_colors,
            "ground_y": b.ground_y,
            "platform_tops": b.platform_tops,
            "door_rect": b.door_rect
        });
        fs::write(
            bdir.join("metadata.json"),
            serde_json::to_string_pretty(&bmeta)?,
        )?;
    }

    fs::write(stage.join("review.png"), encode_rgba_png(&review_img)?)?;

    let meta = serde_json::json!({
        "schema_version": 1,
        "generator_version": GENERATOR_VERSION,
        "pipeline_rev": PIPELINE_REV,
        "kind": "world",
        "aspect": "16:9",
        "asset_id": spec.id,
        "title": if spec.title.is_empty() { &spec.id } else { &spec.title },
        "sprite_size": { "w": spec.parallax.width, "h": spec.parallax.height },
        "parallax_count": 4,
        "tile_size": spec.tileset.tile_size,
        "tile_count": tileset.tiles.len(),
        "building_count": rendered_buildings.len(),
        "review_png": "review.png",
        "buildings": bld_meta_list,
        "atlas_pages": [],
        "directions": [],
        "animations": [],
        "frames": []
    });
    fs::write(
        stage.join("metadata.json"),
        serde_json::to_string_pretty(&meta)?,
    )?;

    let validation = WorldValidationReport {
        ok: true,
        width: spec.parallax.width,
        height: spec.parallax.height,
        parallax_layers: 4,
        tile_count: tileset.tiles.len(),
        building_count: rendered_buildings.len(),
        duration_ms: start.elapsed().as_millis() as u64,
        errors: Vec::new(),
    };
    fs::write(
        stage.join("validation.json"),
        serde_json::to_string_pretty(&validation)?,
    )?;

    let bld_json = serde_json::to_string(&bld_meta_list)?;
    fs::write(
        stage.join("preview.html"),
        render_world_preview_html(spec, &bld_json),
    )?;
    fs::write(stage.join("spec.json"), serde_json::to_string_pretty(spec)?)?;

    replace_dir_atomic(&stage, &abs_out)?;

    Ok(WorldExportResult {
        metadata_path: abs_out.join("metadata.json"),
        output_dir: abs_out,
        validation,
    })
}
