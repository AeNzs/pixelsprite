use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use image::{Rgba, RgbaImage};
use pixelsprite_core::{DirectionSpec, GENERATOR_VERSION, PIPELINE_REV};
use pixelsprite_export::encode_base64;
use serde::{Deserialize, Serialize};

use crate::raster::{bake_vfx_sheet, VfxBakedSheet};
use crate::spec::{VfxError, VfxSpec};

static VFX_STAGE_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VfxValidationReport {
    pub ok: bool,
    pub frame_count: usize,
    pub palette_colors: usize,
    pub stray_dots: usize,
    pub crumbs: usize,
    pub clipped_frames: usize,
    pub empty_frames: usize,
    pub png_bytes: u64,
    pub duration_ms: u64,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct VfxExportResult {
    pub output_dir: PathBuf,
    pub metadata_path: PathBuf,
    pub validation: VfxValidationReport,
}

fn next_power_of_two(n: usize) -> usize {
    n.max(1).next_power_of_two()
}

fn encode_indexed_sheet<F>(
    sheet: &VfxBakedSheet,
    w: usize,
    h: usize,
    keep: F,
) -> Result<Vec<u8>, VfxError>
where
    F: Fn(usize, usize) -> bool,
{
    // Index 0 is transparent; 1..=255 hold opaque palette entries.
    let mut palette = vec![0u8, 0u8, 0u8];
    let max_pal = sheet.colors.len().min(255);
    for c in sheet.colors.iter().take(max_pal) {
        palette.extend_from_slice(c);
    }
    let mut trns = vec![0u8];
    trns.resize(1 + max_pal, 255u8);

    let mut indices = vec![0u8; w * h];
    let cell = sheet.cell;
    let frames = sheet.frames;

    for (ci, grid) in sheet.cells.iter().enumerate() {
        let di = ci / frames;
        let fi = ci % frames;
        let ox = fi * cell;
        let oy = di * cell;
        for (q, &val) in grid.iter().enumerate() {
            if val < 0 || !keep(ci, q) {
                continue;
            }
            let cidx = val as usize;
            if cidx >= max_pal {
                continue;
            }
            let px = ox + (q % cell);
            let py = oy + (q / cell);
            indices[py * w + px] = (cidx + 1) as u8;
        }
    }

    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, w as u32, h as u32);
        encoder.set_color(png::ColorType::Indexed);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::High);
        encoder.set_palette(palette);
        encoder.set_trns(trns);
        let mut writer = encoder
            .write_header()
            .map_err(|e| VfxError::Image(e.to_string()))?;
        writer
            .write_image_data(&indices)
            .map_err(|e| VfxError::Image(e.to_string()))?;
    }
    Ok(out)
}

fn encode_review_png(sheet: &VfxBakedSheet) -> Result<Vec<u8>, VfxError> {
    let dir_picks: Vec<usize> = {
        let n = sheet.directions.len();
        let wanted = [0, n / 4, n / 2, (n * 3) / 4];
        let mut out = Vec::new();
        for idx in wanted {
            let clamped = idx.min(n.saturating_sub(1));
            if !out.contains(&clamped) {
                out.push(clamped);
            }
        }
        out
    };
    let n_cols = sheet.frames.clamp(1, 8);
    let draw_cell = if sheet.cell <= 64 {
        sheet.cell * 2
    } else {
        sheet.cell
    };
    let rev_w = (n_cols * draw_cell) as u32;
    let rev_h = (dir_picks.len() * draw_cell) as u32;
    let mut img = RgbaImage::new(rev_w, rev_h);
    let scale = draw_cell / sheet.cell;

    for (row, &di) in dir_picks.iter().enumerate() {
        let bg = if row < 2 {
            Rgba([38, 42, 59, 255]) // dark #262a3b
        } else {
            Rgba([126, 163, 95, 255]) // light grass #7ea35f
        };
        for py in 0..draw_cell {
            for px in 0..rev_w as usize {
                img.put_pixel(px as u32, (row * draw_cell + py) as u32, bg);
            }
        }

        for col in 0..n_cols {
            let fi = (col * sheet.frames) / n_cols;
            let ci = di * sheet.frames + fi;
            let Some(grid) = sheet.cells.get(ci) else {
                continue;
            };
            for (q, &val) in grid.iter().enumerate() {
                if val < 0 {
                    continue;
                }
                let Some(rgb) = sheet.colors.get(val as usize) else {
                    continue;
                };
                let gx = q % sheet.cell;
                let gy = q / sheet.cell;
                let ox = col * draw_cell + gx * scale;
                let oy = row * draw_cell + gy * scale;
                let px_col = Rgba([rgb[0], rgb[1], rgb[2], 255]);
                for sy in 0..scale {
                    for sx in 0..scale {
                        img.put_pixel((ox + sx) as u32, (oy + sy) as u32, px_col);
                    }
                }
            }
        }
    }

    let mut bytes = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut bytes);
    img.write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|e| VfxError::Image(e.to_string()))?;
    Ok(bytes)
}

fn render_vfx_preview_html(
    spec: &VfxSpec,
    sheet: &VfxBakedSheet,
    meta_json: &str,
    atlas_png: &[u8],
) -> String {
    let data_uri = format!("data:image/png;base64,{}", encode_base64(atlas_png));
    let meta_esc = meta_json.replace("</", "<\\/");
    let title = if spec.title.is_empty() {
        &spec.id
    } else {
        &spec.title
    };
    let dir_opts: String = sheet
        .directions
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let sel = if i == 1.min(sheet.directions.len().saturating_sub(1)) {
                " selected"
            } else {
                ""
            };
            format!(r#"<option value="{}"{sel}>{}</option>"#, d.name, d.name)
        })
        .collect::<Vec<_>>()
        .join("");

    format!(
        r#"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<title>{title} — VFX Preview</title>
<style>
  body {{ margin:0; padding:24px; font-family:system-ui,sans-serif; background:#0f131b; color:#eef1f7; }}
  .panel {{ max-width:680px; margin:0 auto; background:#181e29; border:1px solid #2c3548; border-radius:10px; padding:18px; }}
  .stage {{ margin:14px 0; height:280px; display:flex; align-items:center; justify-content:center; border-radius:8px; border:1px solid #2c3548; background:radial-gradient(circle,#242b3d,#11151d); }}
  .stage.light {{ background:linear-gradient(180deg,#7ea35f,#5f8548); }}
  canvas {{ width:256px; height:256px; image-rendering:pixelated; }}
  .row {{ display:flex; gap:10px; flex-wrap:wrap; align-items:center; }}
  select, button {{ background:#11151e; color:#eef1f7; border:1px solid #2c3548; border-radius:6px; padding:6px 10px; }}
  .meta {{ font-size:12px; color:#9aa5ba; margin-top:10px; }}
</style>
</head>
<body>
<div class="panel">
  <h2 style="margin:0 0 8px">{title}</h2>
  <div class="row">
    <select id="dir">{dir_opts}</select>
    <select id="bg"><option value="dark">Gelap</option><option value="light">Terang</option></select>
    <button id="play" type="button">Jeda</button>
    <button id="step" type="button">+1</button>
  </div>
  <div id="stage" class="stage"><canvas id="cv" width="256" height="256"></canvas></div>
  <div class="meta">{}×{} · {} frame × {} arah · {} fps · {} warna</div>
</div>
<script>
const META = {meta_esc};
const img = new Image();
img.src = "{data_uri}";
const cv = document.getElementById("cv");
const ctx = cv.getContext("2d");
const dirSel = document.getElementById("dir");
const bgSel = document.getElementById("bg");
const stage = document.getElementById("stage");
let playing = true, tick = 0, timer = null;
function draw() {{
  const frames = META.frames.filter(f => f.direction === dirSel.value).sort((a,b) => a.frame_index - b.frame_index);
  if (!frames.length || !img.complete) return;
  const f = frames[tick % frames.length];
  ctx.imageSmoothingEnabled = false;
  ctx.clearRect(0, 0, cv.width, cv.height);
  ctx.drawImage(img, f.rect.x, f.rect.y, f.rect.w, f.rect.h, 0, 0, cv.width, cv.height);
}}
function loop() {{
  if (timer) clearTimeout(timer);
  if (!playing) return;
  timer = setTimeout(() => {{ tick++; draw(); loop(); }}, Math.round(1000 / Math.max(1, META.fps || 16)));
}}
img.onload = () => {{ draw(); loop(); }};
dirSel.onchange = () => {{ tick = 0; draw(); }};
bgSel.onchange = () => {{ stage.className = bgSel.value === "light" ? "stage light" : "stage"; }};
document.getElementById("play").onclick = e => {{ playing = !playing; e.target.textContent = playing ? "Jeda" : "Putar"; loop(); }};
document.getElementById("step").onclick = () => {{ playing = false; document.getElementById("play").textContent = "Putar"; tick++; draw(); }};
</script>
</body>
</html>
"#,
        sheet.cell,
        sheet.cell,
        sheet.frames,
        sheet.directions.len(),
        spec.fps,
        sheet.colors.len()
    )
}

fn replace_dir_atomic(stage: &Path, target: &Path) -> Result<(), VfxError> {
    if target.exists() {
        let backup = target.with_extension("old_vfx_tmp");
        let _ = fs::remove_dir_all(&backup);
        fs::rename(target, &backup)?;
        match fs::rename(stage, target) {
            Ok(()) => {
                let _ = fs::remove_dir_all(&backup);
            }
            Err(err) => {
                let _ = fs::rename(&backup, target);
                return Err(VfxError::Io(err));
            }
        }
    } else {
        fs::rename(stage, target)?;
    }
    Ok(())
}

pub fn render_and_export_vfx(
    spec: &VfxSpec,
    directions_override: Option<&[DirectionSpec]>,
    out_dir: &Path,
) -> Result<VfxExportResult, VfxError> {
    let start = Instant::now();
    let sheet = bake_vfx_sheet(spec, directions_override)?;

    let w = next_power_of_two(sheet.frames) * sheet.cell;
    let h = next_power_of_two(sheet.directions.len()) * sheet.cell;

    let atlas_png = encode_indexed_sheet(&sheet, w, h, |_, _| true)?;
    let (front_png, back_png) = match &sheet.front_masks {
        Some(masks) => {
            let f = encode_indexed_sheet(&sheet, w, h, |ci, q| masks[ci][q])?;
            let b = encode_indexed_sheet(&sheet, w, h, |ci, q| !masks[ci][q])?;
            (Some(f), Some(b))
        }
        None => (None, None),
    };
    let review_png = encode_review_png(&sheet)?;

    let mut frames_json = Vec::with_capacity(sheet.directions.len() * sheet.frames);
    for (di, dir) in sheet.directions.iter().enumerate() {
        let pivot = sheet.pivots[di];
        for fi in 0..sheet.frames {
            frames_json.push(serde_json::json!({
                "animation": "effect",
                "direction": dir.name,
                "frame_index": fi,
                "page": 0,
                "rect": {
                    "x": fi * sheet.cell,
                    "y": di * sheet.cell,
                    "w": sheet.cell,
                    "h": sheet.cell
                },
                "pivot": {
                    "x": pivot[0],
                    "y": pivot[1]
                }
            }));
        }
    }

    let frame_dur_ms = (1000.0 / spec.fps.max(1) as f32).round().max(16.0) as u32;
    let frame_durations = vec![frame_dur_ms; sheet.frames];

    let mut page_obj = serde_json::json!({
        "page": 0,
        "w": w,
        "h": h,
        "png": "atlas.png"
    });
    if front_png.is_some() && back_png.is_some() {
        if let Some(obj) = page_obj.as_object_mut() {
            obj.insert(
                "front_png".to_string(),
                serde_json::Value::String("atlas_front.png".to_string()),
            );
            obj.insert(
                "back_png".to_string(),
                serde_json::Value::String("atlas_back.png".to_string()),
            );
        }
    }

    let dirs_json: Vec<serde_json::Value> = sheet
        .directions
        .iter()
        .map(|d| serde_json::json!({ "name": d.name, "yaw_deg": d.yaw_deg }))
        .collect();

    let pivots_json: Vec<[i32; 2]> = sheet.pivots.clone();
    let meta = serde_json::json!({
        "schema_version": 1,
        "generator_version": GENERATOR_VERSION,
        "pipeline_rev": PIPELINE_REV,
        "kind": "vfx",
        "asset_id": spec.id,
        "title": if spec.title.is_empty() { &spec.id } else { &spec.title },
        "place": spec.place,
        "split": spec.split.is_some(),
        "split_y": spec.split,
        "fps": spec.fps,
        "loop": spec.loop_anim,
        "sprite_size": { "w": sheet.cell, "h": sheet.cell },
        "atlas_pages": [page_obj],
        "palette": {
            "max_colors": 64,
            "actual_colors": sheet.colors.len(),
            "transparent_index": 0
        },
        "directions": dirs_json,
        "pivots": pivots_json,
        "animations": [{
            "name": "effect",
            "loop": spec.loop_anim,
            "frame_durations_ms": frame_durations,
            "frame_count": sheet.frames
        }],
        "frames": frames_json
    });
    let meta_json = serde_json::to_string_pretty(&meta)?;

    let mut errors = Vec::new();
    if sheet.empty_frames > 0 {
        errors.push(format!("{} empty frame(s)", sheet.empty_frames));
    }
    let png_bytes = atlas_png.len() as u64;
    let validation = VfxValidationReport {
        ok: errors.is_empty(),
        frame_count: sheet.cells.len(),
        palette_colors: sheet.colors.len(),
        stray_dots: sheet.stray_dots,
        crumbs: sheet.crumbs,
        clipped_frames: sheet.clipped_frames,
        empty_frames: sheet.empty_frames,
        png_bytes,
        duration_ms: start.elapsed().as_millis() as u64,
        errors,
    };
    let val_json = serde_json::to_string_pretty(&validation)?;
    let preview_html = render_vfx_preview_html(spec, &sheet, &meta_json, &atlas_png);

    let abs_out = if out_dir.is_absolute() {
        out_dir.to_path_buf()
    } else {
        std::env::current_dir()?.join(out_dir)
    };
    let parent = abs_out.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let seq = VFX_STAGE_SEQ.fetch_add(1, Ordering::Relaxed);
    let stage = parent.join(format!(".vfx_stage_{}_{}", std::process::id(), seq));
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage)?;

    fs::write(stage.join("atlas.png"), &atlas_png)?;
    if let (Some(f), Some(b)) = (front_png, back_png) {
        fs::write(stage.join("atlas_front.png"), f)?;
        fs::write(stage.join("atlas_back.png"), b)?;
    }
    fs::write(stage.join("review.png"), &review_png)?;
    fs::write(stage.join("metadata.json"), meta_json.as_bytes())?;
    fs::write(stage.join("validation.json"), val_json.as_bytes())?;
    fs::write(stage.join("preview.html"), preview_html.as_bytes())?;
    fs::write(stage.join("spec.json"), serde_json::to_string_pretty(spec)?)?;

    replace_dir_atomic(&stage, &abs_out)?;

    Ok(VfxExportResult {
        metadata_path: abs_out.join("metadata.json"),
        output_dir: abs_out,
        validation,
    })
}
