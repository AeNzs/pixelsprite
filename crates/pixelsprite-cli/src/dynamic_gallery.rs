use std::fs;
use std::path::Path;

use serde_json::{json, Value};

fn to_forward_slash(path: &Path) -> String {
    path.components()
        .filter_map(|c| match c {
            std::path::Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn read_json_file(path: &Path) -> Option<Value> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<Value>(&raw).ok()
}

fn join_rel(rel_dir: &str, file: &str) -> String {
    let clean_file = file.trim_start_matches('/');
    if rel_dir.is_empty() {
        clean_file.to_string()
    } else {
        format!("{rel_dir}/{clean_file}")
    }
}

fn collect_bundles(root: &Path, dir: &Path, out: &mut Vec<Value>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    let mut subdirs = Vec::new();
    let mut has_metadata = false;
    let mut has_effects_manifest = false;

    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if file_type.is_file() && name_str == "metadata.json" {
            has_metadata = true;
        } else if file_type.is_file() && name_str == "effects.json" {
            has_effects_manifest = true;
        } else if file_type.is_dir() && !name_str.starts_with('.') {
            subdirs.push(entry.path());
        }
    }

    let mut is_world_bundle = false;
    if has_metadata {
        if let Some(asset) = build_asset_entry(root, dir) {
            is_world_bundle = asset.get("kind").and_then(Value::as_str) == Some("world");
            out.push(asset);
        }
    }

    subdirs.sort();
    for subdir in subdirs {
        let sname = subdir.file_name().and_then(|n| n.to_str());
        // Skip attached monster vfx/ subdirectories and world inner subdirs so they don't appear as orphan cards.
        if has_metadata && has_effects_manifest && sname == Some("vfx") {
            continue;
        }
        if is_world_bundle && matches!(sname, Some("buildings" | "tileset" | "parallax")) {
            continue;
        }
        collect_bundles(root, &subdir, out);
    }
}

fn build_asset_entry(root: &Path, bundle_dir: &Path) -> Option<Value> {
    let meta = read_json_file(&bundle_dir.join("metadata.json"))?;
    let validation = read_json_file(&bundle_dir.join("validation.json"));
    let config = read_json_file(&bundle_dir.join("config.json"));

    let rel_path = bundle_dir.strip_prefix(root).unwrap_or(bundle_dir);
    let rel_dir = to_forward_slash(rel_path);

    let group = match rel_path.parent() {
        Some(parent) => {
            let g = to_forward_slash(parent);
            if g.is_empty() {
                "root".to_string()
            } else {
                g
            }
        }
        None => "root".to_string(),
    };

    let id = meta
        .get("asset_id")
        .and_then(Value::as_str)
        .or_else(|| bundle_dir.file_name().and_then(|n| n.to_str()))
        .unwrap_or("unknown")
        .to_string();

    let kind = meta
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("character")
        .to_string();

    let archetype = if kind == "vfx" {
        "vfx".to_string()
    } else if kind == "world" {
        "world".to_string()
    } else {
        config
            .as_ref()
            .and_then(|c| c.get("spec"))
            .and_then(|s| s.get("archetype"))
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string()
    };

    let review_png = meta
        .get("review_png")
        .and_then(Value::as_str)
        .map(|f| Value::String(join_rel(&rel_dir, f)))
        .unwrap_or(Value::Null);
    let building_count = meta.get("building_count").cloned().unwrap_or(json!(0));
    let tile_count = meta.get("tile_count").cloned().unwrap_or(json!(0));
    let parallax_count = meta.get("parallax_count").cloned().unwrap_or(json!(0));

    let attached_effects: Vec<Value> = read_json_file(&bundle_dir.join("effects.json"))
        .and_then(|v| v.as_array().cloned())
        .map(|items| {
            items
                .into_iter()
                .filter_map(|item| {
                    let eff_id = item.get("id").and_then(Value::as_str)?;
                    let trigger = item.get("trigger").and_then(Value::as_str)?;
                    let rel_sub = item.get("path").and_then(Value::as_str)?;
                    let eff_dir = bundle_dir.join(rel_sub);
                    let eff_meta = read_json_file(&eff_dir.join("metadata.json"))?;
                    let eff_rel = join_rel(&rel_dir, rel_sub);
                    let page0 = eff_meta.get("atlas_pages")?.as_array()?.first()?;
                    let png = page0
                        .get("png")
                        .and_then(Value::as_str)
                        .map(|f| join_rel(&eff_rel, f))
                        .unwrap_or_default();
                    let front_png = page0
                        .get("front_png")
                        .and_then(Value::as_str)
                        .map(|f| join_rel(&eff_rel, f));
                    let back_png = page0
                        .get("back_png")
                        .and_then(Value::as_str)
                        .map(|f| join_rel(&eff_rel, f));
                    Some(json!({
                        "id": eff_id,
                        "trigger": trigger,
                        "split": front_png.is_some() && back_png.is_some(),
                        "png": png,
                        "front_png": front_png,
                        "back_png": back_png,
                        "fps": eff_meta.get("fps").cloned().unwrap_or(json!(16)),
                        "frames": eff_meta.get("frames").cloned().unwrap_or_else(|| json!([])),
                        "animations": eff_meta.get("animations").cloned().unwrap_or_else(|| json!([]))
                    }))
                })
                .collect()
        })
        .unwrap_or_default();

    let atlas_pages: Vec<Value> = meta
        .get("atlas_pages")
        .and_then(Value::as_array)
        .map(|pages| {
            pages
                .iter()
                .map(|p| {
                    let page = p.get("page").cloned().unwrap_or(json!(0));
                    let w = p.get("w").cloned().unwrap_or(json!(0));
                    let h = p.get("h").cloned().unwrap_or(json!(0));
                    let png = p
                        .get("png")
                        .and_then(Value::as_str)
                        .map(|f| join_rel(&rel_dir, f))
                        .unwrap_or_default();
                    let webp = p
                        .get("webp")
                        .and_then(Value::as_str)
                        .map(|f| join_rel(&rel_dir, f))
                        .unwrap_or_default();
                    json!({
                        "page": page,
                        "w": w,
                        "h": h,
                        "png": png,
                        "webp": webp
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let preview_url = if bundle_dir.join("preview.html").is_file() {
        Value::String(join_rel(&rel_dir, "preview.html"))
    } else {
        Value::Null
    };

    let palette_colors = validation
        .as_ref()
        .and_then(|v| v.get("palette_colors"))
        .and_then(Value::as_u64)
        .or_else(|| {
            meta.get("palette")
                .and_then(|p| p.get("actual_colors"))
                .and_then(Value::as_u64)
        })
        .unwrap_or(0);

    let png_bytes = validation
        .as_ref()
        .and_then(|v| v.get("png_bytes"))
        .and_then(Value::as_u64)
        .unwrap_or(0);

    let webp_bytes = validation
        .as_ref()
        .and_then(|v| v.get("webp_bytes"))
        .and_then(Value::as_u64)
        .unwrap_or(0);

    let disconnected_frames = validation
        .as_ref()
        .and_then(|v| v.get("disconnected_frames"))
        .and_then(Value::as_u64)
        .unwrap_or(0);

    let clipped_frames = validation
        .as_ref()
        .and_then(|v| v.get("clipped_frames"))
        .and_then(Value::as_u64)
        .unwrap_or(0);

    let ok = validation
        .as_ref()
        .and_then(|v| v.get("ok"))
        .and_then(Value::as_bool)
        .unwrap_or(true);

    let framing_warning = validation
        .as_ref()
        .and_then(|v| v.get("framing_warning"))
        .cloned()
        .unwrap_or(Value::Null);

    let connectivity_warning = validation
        .as_ref()
        .and_then(|v| v.get("connectivity_warning"))
        .cloned()
        .unwrap_or(Value::Null);

    let sprite_size = meta
        .get("sprite_size")
        .cloned()
        .unwrap_or_else(|| json!({ "w": 64, "h": 64 }));

    let directions = meta.get("directions").cloned().unwrap_or_else(|| json!([]));

    let animations = meta.get("animations").cloned().unwrap_or_else(|| json!([]));

    let frames = meta.get("frames").cloned().unwrap_or_else(|| json!([]));

    Some(json!({
        "id": id,
        "kind": kind,
        "group": group,
        "path": rel_dir,
        "archetype": archetype,
        "attached_effects": attached_effects,
        "ok": ok,
        "preview_url": preview_url,
        "sprite_size": sprite_size,
        "palette_colors": palette_colors,
        "png_bytes": png_bytes,
        "webp_bytes": webp_bytes,
        "clipped_frames": clipped_frames,
        "disconnected_frames": disconnected_frames,
        "framing_warning": framing_warning,
        "connectivity_warning": connectivity_warning,
        "atlas_pages": atlas_pages,
        "review_png": review_png,
        "building_count": building_count,
        "tile_count": tile_count,
        "parallax_count": parallax_count,
        "directions": directions,
        "animations": animations,
        "frames": frames
    }))
}

pub(crate) fn scan_assets_json(root: &Path) -> Value {
    let mut assets = Vec::new();
    collect_bundles(root, root, &mut assets);
    assets.sort_by(|a, b| {
        let ga = a.get("group").and_then(Value::as_str).unwrap_or("");
        let gb = b.get("group").and_then(Value::as_str).unwrap_or("");
        let ia = a.get("id").and_then(Value::as_str).unwrap_or("");
        let ib = b.get("id").and_then(Value::as_str).unwrap_or("");
        (ga, ia).cmp(&(gb, ib))
    });
    json!({ "assets": assets })
}

pub(crate) fn render_dynamic_gallery_html() -> &'static str {
    r##"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<title>Bestiarium — pixelsprite</title>
<style>
  :root {
    --bg: #0f131b;
    --panel: #181e29;
    --border: #2c3548;
    --text: #eef1f7;
    --muted: #9aa5ba;
    --accent: #70b7ff;
    --ok: #3fd182;
    --err: #ff6b6b;
    --warn: #f6c453;
    --card-canvas: 192px;
    --card-stage: 220px;
    --card-min: 248px;
  }
  * { box-sizing: border-box; }
  body {
    margin: 0;
    padding: 20px 24px 36px;
    font-family: system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
    background: var(--bg);
    color: var(--text);
  }
  .wrap {
    max-width: 1360px;
    margin: 0 auto;
  }
  .topbar {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 14px;
  }
  h1 {
    margin: 0;
    font-size: 26px;
    letter-spacing: -0.02em;
  }
  .stats {
    font-size: 13px;
    color: var(--muted);
  }
  .stats strong { color: var(--text); }
  .toolbar {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 12px 14px;
    display: flex;
    flex-wrap: wrap;
    gap: 10px 12px;
    align-items: flex-end;
    margin-bottom: 16px;
  }
  .ctrl {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11px;
    color: var(--muted);
  }
  .ctrl.grow { flex: 1 1 180px; }
  select, input, button, .file-btn {
    background: #11151e;
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 7px 10px;
    font-size: 13px;
    font-family: inherit;
  }
  button, .file-btn {
    cursor: pointer;
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  button:hover, .file-btn:hover { border-color: var(--accent); }
  button.primary, .file-btn.primary {
    background: #d8c8a8;
    color: #181a1f;
    border-color: #d8c8a8;
  }
  .hidden { display: none !important; }
  .banner {
    background: var(--panel);
    border: 1px dashed var(--accent);
    border-radius: 10px;
    padding: 16px 18px;
    margin-bottom: 16px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .banner p {
    margin: 4px 0 0;
    font-size: 13px;
    color: var(--muted);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(var(--card-min), 1fr));
    gap: 14px;
  }
  .card {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 10px;
    overflow: hidden;
    text-decoration: none;
    color: inherit;
    display: flex;
    flex-direction: column;
    transition: border-color 0.12s ease, transform 0.12s ease;
  }
  .card:hover {
    border-color: var(--accent);
    transform: translateY(-2px);
  }
  .stage {
    position: relative;
    height: var(--card-stage);
    display: flex;
    align-items: center;
    justify-content: center;
    border-bottom: 1px solid var(--border);
  }
  .bg-forest {
    background: linear-gradient(180deg, #2d4331 0%, #3d5a3b 64%, #2a3d28 100%);
  }
  .bg-dark {
    background: radial-gradient(circle at 50% 62%, #242b3d 0%, #11151d 78%);
  }
  .bg-snow {
    background: linear-gradient(180deg, #8aa0b8 0%, #c8d6e5 64%, #9bb1c7 100%);
  }
  .bg-check {
    background:
      linear-gradient(45deg, #1b202b 25%, transparent 25%),
      linear-gradient(-45deg, #1b202b 25%, transparent 25%),
      linear-gradient(45deg, transparent 75%, #1b202b 75%),
      linear-gradient(-45deg, transparent 75%, #1b202b 75%);
    background-size: 16px 16px;
    background-position: 0 0, 0 8px, 8px -8px, -8px 0;
  }
  canvas {
    width: var(--card-canvas);
    height: var(--card-canvas);
    image-rendering: pixelated;
    image-rendering: crisp-edges;
  }
  .badge {
    position: absolute;
    top: 8px;
    right: 8px;
    font-size: 10px;
    padding: 2px 6px;
    border-radius: 4px;
    font-weight: 700;
    letter-spacing: 0.04em;
    background: rgba(15, 19, 27, 0.78);
  }
  .badge-ok { color: var(--ok); }
  .badge-warn { color: var(--warn); }
  .badge-err { color: var(--err); }
  .group-tag {
    position: absolute;
    top: 8px;
    left: 8px;
    font-size: 10px;
    padding: 2px 6px;
    border-radius: 4px;
    color: var(--text);
    background: rgba(15, 19, 27, 0.72);
    max-width: 130px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .card-body {
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .title {
    font-weight: 700;
    font-size: 15px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sub {
    font-size: 12px;
    color: var(--muted);
  }
  .warn {
    font-size: 11px;
    color: var(--warn);
    margin-top: 2px;
  }
  .empty {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 28px;
    text-align: center;
    color: var(--muted);
  }
  .footer-note {
    margin-top: 14px;
    font-size: 12px;
    color: var(--muted);
  }
</style>
</head>
<body>
<div class="wrap">
  <div class="topbar">
    <h1>Bestiarium</h1>
    <div id="stats" class="stats">Memindai aset...</div>
  </div>

  <div id="pickerBanner" class="banner hidden">
    <div>
      <strong>Mode Offline (file://)</strong>
      <p>Pilih folder <code>output/</code> untuk memindai seluruh subfolder secara otomatis tanpa server, atau jalankan <code>pixelsprite serve output</code>.</p>
    </div>
    <label class="file-btn primary">
      Pilih Folder Output
      <input id="dirPicker" type="file" webkitdirectory multiple class="hidden">
    </label>
  </div>

  <div class="toolbar">
    <label class="ctrl">Folder / Kategori
      <select id="groupFilter">
        <option value="all">Semua folder</option>
      </select>
    </label>
    <label class="ctrl">Arketipe
      <select id="archFilter">
        <option value="all">Semua arketipe</option>
        <option value="biped">Biped</option>
        <option value="quadruped">Quadruped</option>
        <option value="flying">Flying</option>
        <option value="blob">Blob</option>
        <option value="vfx">VFX (8 arah)</option>
        <option value="world">World / Latar (16:9)</option>
      </select>
    </label>
    <label class="ctrl grow">Cari nama
      <input id="searchInput" type="search" placeholder="Cari aset...">
    </label>
    <label class="ctrl">Gerakan
      <select id="animSelect">
        <option value="idle">Diam (idle)</option>
        <option value="walk">Jalan (walk)</option>
        <option value="attack">Serang (attack)</option>
        <option value="hit">Terkena (hit)</option>
        <option value="death">Kalah (death)</option>
        <option value="special">Khusus (special)</option>
        <option value="jump">Lompat (jump)</option>
        <option value="fall">Jatuh (fall)</option>
        <option value="dodge_roll">Guling (dodge_roll)</option>
        <option value="ground_slam">Hantam (ground_slam)</option>
        <option value="ledge_grab">Pegang tepi (ledge_grab)</option>
      </select>
    </label>
    <label class="ctrl">Arah
      <select id="dirSelect">
        <option value="front">Depan (0°)</option>
        <option value="front_diag" selected>Serong depan (45°)</option>
        <option value="side">Samping (90°)</option>
        <option value="back_diag">Serong belakang (135°)</option>
        <option value="back">Belakang (180°)</option>
      </select>
    </label>
    <label class="ctrl">Latar
      <select id="bgSelect">
        <option value="bg-forest" selected>Hutan</option>
        <option value="bg-dark">Gelap</option>
        <option value="bg-snow">Salju</option>
        <option value="bg-check">Checkerboard</option>
      </select>
    </label>
    <label class="ctrl">Ukuran
      <select id="zoomSelect">
        <option value="128">Normal (128px)</option>
        <option value="192" selected>Besar (192px)</option>
        <option value="256">Extra (256px)</option>
      </select>
    </label>
    <button id="vfxBtn" class="primary" type="button">VFX: Nyala</button>
    <button id="playBtn" class="primary" type="button">Jeda</button>
    <button id="stepBtn" type="button">+1 bingkai</button>
    <button id="reloadBtn" type="button">Muat ulang</button>
  </div>

  <div id="grid" class="grid"></div>
  <div id="emptyState" class="empty hidden">Belum ada aset yang cocok dengan filter atau belum ada folder bundle yang dipilih.</div>
  <div class="footer-note">Galeri ini memindai folder output secara otomatis. Cukup render aset baru ke subfolder mana pun lalu klik <strong>Muat ulang</strong>.</div>
</div>
<script>
const statsEl = document.getElementById("stats");
const pickerBanner = document.getElementById("pickerBanner");
const dirPicker = document.getElementById("dirPicker");
const groupFilter = document.getElementById("groupFilter");
const archFilter = document.getElementById("archFilter");
const searchInput = document.getElementById("searchInput");
const animSelect = document.getElementById("animSelect");
const dirSelect = document.getElementById("dirSelect");
const bgSelect = document.getElementById("bgSelect");
const zoomSelect = document.getElementById("zoomSelect");
const vfxBtn = document.getElementById("vfxBtn");
const playBtn = document.getElementById("playBtn");
const stepBtn = document.getElementById("stepBtn");
const reloadBtn = document.getElementById("reloadBtn");
const gridEl = document.getElementById("grid");
const emptyStateEl = document.getElementById("emptyState");

let assets = [];
let cards = [];
let canvases = [];
const atlasCache = new Map();
const vfxCache = new Map();
let vfxEnabled = true;
let objectUrls = [];
let mode = "http";
let playing = true;
let frameTick = 0;
let timerId = null;

function revokeObjectUrls() {
  for (const url of objectUrls) {
    URL.revokeObjectURL(url);
  }
  objectUrls = [];
}

function encodeRelPath(rel) {
  return rel.split("/").map((seg) => encodeURIComponent(seg)).join("/");
}

function smallestSizeLabel(asset) {
  const png = Number(asset.png_bytes || 0);
  const webp = Number(asset.webp_bytes || 0);
  if (png > 0 && (webp === 0 || png <= webp)) {
    return (png / 1024).toFixed(1) + " KB PNG";
  }
  if (webp > 0) {
    return (webp / 1024).toFixed(1) + " KB WebP";
  }
  return "size ?";
}

function assetKey(asset, idx) {
  return asset.group + "/" + asset.id + "#" + idx;
}

function populateGroups() {
  const prev = groupFilter.value;
  const groups = Array.from(new Set(assets.map((a) => a.group))).sort();
  groupFilter.textContent = "";
  const allOpt = document.createElement("option");
  allOpt.value = "all";
  allOpt.textContent = "Semua folder (" + groups.length + ")";
  groupFilter.appendChild(allOpt);
  for (const g of groups) {
    const opt = document.createElement("option");
    opt.value = g;
    opt.textContent = g;
    groupFilter.appendChild(opt);
  }
  if (groups.includes(prev)) {
    groupFilter.value = prev;
  }
}

function updateStats() {
  const groups = new Set(assets.map((a) => a.group)).size;
  const okCount = assets.filter((a) => a.ok && !a.disconnected_frames && !a.clipped_frames).length;
  const warnCount = assets.filter((a) => a.framing_warning || a.connectivity_warning || a.disconnected_frames > 0).length;
  const visible = cards.filter((c) => !c.classList.contains("hidden")).length;
  statsEl.textContent = "";
  const s = document.createElement("span");
  s.textContent = visible + "/" + assets.length + " aset · " + groups + " folder · " + okCount + " OK" + (warnCount ? " · " + warnCount + " warn" : "");
  statsEl.appendChild(s);
}

function applyFilters() {
  const grp = groupFilter.value;
  const arch = archFilter.value;
  const q = searchInput.value.trim().toLowerCase();
  let visibleCount = 0;
  for (const card of cards) {
    const matchGrp = grp === "all" || card.dataset.group === grp;
    const matchArch = arch === "all" || card.dataset.arch === arch;
    const matchName = !q || (card.dataset.name || "").includes(q) || (card.dataset.group || "").toLowerCase().includes(q);
    const show = matchGrp && matchArch && matchName;
    card.classList.toggle("hidden", !show);
    if (show) visibleCount += 1;
  }
  emptyStateEl.classList.toggle("hidden", visibleCount > 0);
  updateStats();
}

function applyBg() {
  const cls = "stage " + bgSelect.value;
  for (const st of gridEl.querySelectorAll(".stage")) {
    st.className = cls;
  }
}

function applyZoom() {
  const sz = Number(zoomSelect.value) || 192;
  const stageH = sz + 28;
  const cardMin = Math.max(220, sz + 56);
  document.documentElement.style.setProperty("--card-canvas", sz + "px");
  document.documentElement.style.setProperty("--card-stage", stageH + "px");
  document.documentElement.style.setProperty("--card-min", cardMin + "px");
  for (const c of canvases) {
    c.width = sz;
    c.height = sz;
  }
  drawAll();
}

function loadAtlases() {
  atlasCache.clear();
  vfxCache.clear();
  assets.forEach((asset, idx) => {
    const key = assetKey(asset, idx);
    const pages = new Map();
    for (const p of (asset.atlas_pages || [])) {
      const img = new Image();
      img.onload = () => drawAll();
      const src = p.url || (p.png ? encodeRelPath(p.png) : (p.webp ? encodeRelPath(p.webp) : ""));
      if (src) {
        img.src = src;
        pages.set(p.page, img);
      }
    }
    if (asset.kind === "world" && asset.review_png) {
      const wImg = new Image();
      wImg.onload = () => drawAll();
      wImg.src = encodeRelPath(asset.review_png);
      pages.set("world_review", wImg);
    }
    atlasCache.set(key, pages);

    const effMap = new Map();
    for (const eff of (asset.attached_effects || [])) {
      const entry = { full: null, front: null, back: null };
      const mkImg = (src) => {
        if (!src) return null;
        const im = new Image();
        im.onload = () => drawAll();
        im.src = src.startsWith("blob:") ? src : encodeRelPath(src);
        return im;
      };
      entry.full = mkImg(eff.url || eff.png);
      entry.front = mkImg(eff.front_url || eff.front_png);
      entry.back = mkImg(eff.back_url || eff.back_png);
      effMap.set(eff.trigger, entry);
    }
    vfxCache.set(key, effMap);
  });
}

function renderGrid() {
  gridEl.textContent = "";
  cards = [];
  canvases = [];
  const bgCls = "stage " + bgSelect.value;

  assets.forEach((asset, idx) => {
    const key = assetKey(asset, idx);
    const isLink = Boolean(asset.preview_url && mode === "http");
    const card = document.createElement(isLink ? "a" : "div");
    card.className = "card";
    if (isLink) {
      card.href = encodeRelPath(asset.preview_url);
    }
    card.dataset.group = asset.group;
    card.dataset.arch = asset.archetype;
    card.dataset.name = (asset.id || "").toLowerCase();

    const stage = document.createElement("div");
    stage.className = bgCls;

    const canvas = document.createElement("canvas");
    canvas.className = "sprite-canvas";
    const zoomSz = Number(zoomSelect.value) || 192;
    canvas.width = zoomSz;
    canvas.height = zoomSz;
    canvas.dataset.key = key;
    stage.appendChild(canvas);

    const groupTag = document.createElement("span");
    groupTag.className = "group-tag";
    groupTag.textContent = asset.group;
    stage.appendChild(groupTag);

    const badge = document.createElement("span");
    const hasErr = !asset.ok || Number(asset.clipped_frames || 0) > 0;
    const hasWarn = !hasErr && (Boolean(asset.framing_warning) || Boolean(asset.connectivity_warning) || Number(asset.disconnected_frames || 0) > 0);
    badge.className = "badge " + (hasErr ? "badge-err" : (hasWarn ? "badge-warn" : "badge-ok"));
    badge.textContent = hasErr ? "ERR" : (hasWarn ? "WARN" : "OK");
    stage.appendChild(badge);

    const body = document.createElement("div");
    body.className = "card-body";

    const title = document.createElement("div");
    title.className = "title";
    title.textContent = asset.id;
    body.appendChild(title);

    const sub = document.createElement("div");
    sub.className = "sub";
    const sw = Number((asset.sprite_size && asset.sprite_size.w) || 64);
    const sh = Number((asset.sprite_size && asset.sprite_size.h) || 64);
    const vfxTag = (asset.attached_effects && asset.attached_effects.length) ? " · VFX×" + asset.attached_effects.length : "";
    if (asset.kind === "world") {
      sub.textContent = "world 16:9 · " + sw + "×" + sh + " · " + Number(asset.building_count || 0) + " bangunan · " + Number(asset.tile_count || 0) + " tile";
    } else {
      sub.textContent = asset.archetype + " · " + sw + "×" + sh + " · " + Number(asset.palette_colors || 0) + " warna · " + smallestSizeLabel(asset) + vfxTag;
    }
    body.appendChild(sub);

    const warnText = asset.connectivity_warning || asset.framing_warning;
    if (warnText) {
      const warnEl = document.createElement("div");
      warnEl.className = "warn";
      warnEl.textContent = String(warnText);
      body.appendChild(warnEl);
    }

    card.appendChild(stage);
    card.appendChild(body);
    gridEl.appendChild(card);
    cards.push(card);
    canvases.push(canvas);
  });

  populateGroups();
  loadAtlases();
  applyFilters();
  drawAll();
}

function isVfxAsset(asset) {
  return asset.kind === "vfx" || (Array.isArray(asset.animations) && asset.animations.length === 1 && asset.animations[0].name === "effect");
}

function getFrameList(asset, animName, dirName) {
  const all = asset.frames || [];
  const frames = all.filter((f) => f.animation === animName && f.direction === dirName);
  if (frames.length) return frames.sort((a, b) => a.frame_index - b.frame_index);
  const byAnim = all.filter((f) => f.animation === animName);
  if (byAnim.length) return byAnim.sort((a, b) => a.frame_index - b.frame_index);
  const byDir = all.filter((f) => f.direction === dirName);
  if (byDir.length) return byDir.sort((a, b) => a.frame_index - b.frame_index);
  return all.slice().sort((a, b) => a.frame_index - b.frame_index);
}

function drawOne(canvas, idx) {
  const asset = assets[idx];
  if (!asset) return;
  if (asset.kind === "world") {
    const pages = atlasCache.get(canvas.dataset.key);
    const wImg = pages ? pages.get("world_review") : null;
    const ctx = canvas.getContext("2d");
    ctx.imageSmoothingEnabled = false;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    if (wImg && wImg.complete && wImg.naturalWidth > 0) {
      const ratio = wImg.naturalWidth / wImg.naturalHeight;
      const dw = canvas.width;
      const dh = Math.min(canvas.height, dw / ratio);
      const dy = (canvas.height - dh) * 0.5;
      ctx.drawImage(wImg, 0, dy, dw, dh);
    }
    return;
  }
  const isVfx = isVfxAsset(asset);
  const targetAnim = isVfx ? "effect" : animSelect.value;
  const list = getFrameList(asset, targetAnim, dirSelect.value);
  if (!list.length) return;
  const frame = list[frameTick % list.length];
  const pages = atlasCache.get(canvas.dataset.key);
  const img = pages ? pages.get(frame.page) : null;
  const ctx = canvas.getContext("2d");
  ctx.imageSmoothingEnabled = false;
  ctx.clearRect(0, 0, canvas.width, canvas.height);

  let effSpec = null;
  let effImgs = null;
  let effFrame = null;
  if (vfxEnabled && !isVfx && asset.attached_effects && asset.attached_effects.length) {
    effSpec = asset.attached_effects.find((e) => e.trigger === animSelect.value) || null;
    if (effSpec) {
      const effList = getFrameList(effSpec, "effect", dirSelect.value);
      if (effList.length) {
        effFrame = effList[frameTick % effList.length];
        const effMap = vfxCache.get(canvas.dataset.key);
        effImgs = effMap ? effMap.get(effSpec.trigger) : null;
      }
    }
  }

  const hasOverlay = Boolean(effSpec && effFrame && effImgs && (effImgs.full || (effImgs.back && effImgs.front)));
  const scale = hasOverlay ? 0.78 : 1.0;
  const drawW = canvas.width * scale;
  const drawH = canvas.height * scale;
  const ox = (canvas.width - drawW) * 0.5;
  const oy = (canvas.height - drawH) * 0.5;
  let vfxX = ox;
  let vfxY = oy;
  if (hasOverlay && frame.pivot && effFrame.pivot && frame.rect.w && frame.rect.h) {
    vfxX = ox + ((frame.pivot.x - effFrame.pivot.x) / frame.rect.w) * drawW;
    vfxY = oy + ((frame.pivot.y - effFrame.pivot.y) / frame.rect.h) * drawH;
  }

  const blit = (im, fr, dx, dy) => {
    if (im && fr && im.complete && im.naturalWidth > 0) {
      ctx.drawImage(im, fr.rect.x, fr.rect.y, fr.rect.w, fr.rect.h, dx, dy, drawW, drawH);
    }
  };

  if (effSpec && effSpec.split && effImgs && effImgs.back && effImgs.front) {
    blit(effImgs.back, effFrame, vfxX, vfxY);
    blit(img, frame, ox, oy);
    blit(effImgs.front, effFrame, vfxX, vfxY);
  } else {
    blit(img, frame, ox, oy);
    if (effImgs && effImgs.full) {
      blit(effImgs.full, effFrame, vfxX, vfxY);
    }
  }
}

function drawAll() {
  for (let i = 0; i < canvases.length; i += 1) {
    drawOne(canvases[i], i);
  }
}

function currentDurationMs() {
  const anim = animSelect.value;
  for (const asset of assets) {
    const found = (asset.animations || []).find((a) => a.name === anim);
    if (found && found.frame_durations_ms && found.frame_durations_ms.length) {
      return found.frame_durations_ms[frameTick % found.frame_durations_ms.length] || 160;
    }
  }
  return 160;
}

function schedule() {
  if (timerId !== null) {
    clearTimeout(timerId);
    timerId = null;
  }
  if (!playing) return;
  timerId = setTimeout(() => {
    frameTick += 1;
    drawAll();
    schedule();
  }, currentDurationMs());
}

async function loadFromApi() {
  if (location.protocol === "file:") {
    mode = "file";
    pickerBanner.classList.remove("hidden");
    statsEl.textContent = "Pilih folder output untuk mulai";
    emptyStateEl.classList.remove("hidden");
    return;
  }
  try {
    const res = await fetch("/api/assets", { cache: "no-store" });
    if (!res.ok) throw new Error("HTTP " + res.status);
    const data = await res.json();
    revokeObjectUrls();
    mode = "http";
    pickerBanner.classList.add("hidden");
    assets = Array.isArray(data.assets) ? data.assets : [];
    renderGrid();
    schedule();
  } catch (err) {
    mode = "file";
    pickerBanner.classList.remove("hidden");
    statsEl.textContent = "API tidak tersedia — pilih folder output";
    emptyStateEl.classList.remove("hidden");
  }
}

async function readFileJson(file) {
  if (!file) return null;
  try {
    return JSON.parse(await file.text());
  } catch {
    return null;
  }
}

async function loadFromDirectoryFiles(fileList) {
  revokeObjectUrls();
  const byPath = new Map();
  const bundleDirs = new Set();

  for (const file of fileList) {
    const relRaw = (file.webkitRelativePath || file.name).replace(/\\/g, "/");
    const parts = relRaw.split("/").filter(Boolean);
    if (parts.some((seg) => seg.startsWith("."))) continue;
    const rel = parts.join("/");
    byPath.set(rel, file);
    if (parts[parts.length - 1] === "metadata.json") {
      parts.pop();
      bundleDirs.add(parts.join("/"));
    }
  }

  const parsed = [];
  const skipDirs = new Set();
  for (const dir of Array.from(bundleDirs).sort()) {
    const prefix = dir ? dir + "/" : "";
    const effManifest = await readFileJson(byPath.get(prefix + "effects.json"));
    if (Array.isArray(effManifest)) {
      for (const item of effManifest) {
        if (item && item.path) {
          skipDirs.add(prefix + item.path);
        }
      }
    }
  }

  for (const dir of Array.from(bundleDirs).sort()) {
    if (skipDirs.has(dir)) continue;
    const prefix = dir ? dir + "/" : "";
    const meta = await readFileJson(byPath.get(prefix + "metadata.json"));
    if (!meta) continue;
    const val = await readFileJson(byPath.get(prefix + "validation.json"));
    const cfg = await readFileJson(byPath.get(prefix + "config.json"));
    const effManifest = await readFileJson(byPath.get(prefix + "effects.json"));

    const segments = dir.split("/").filter(Boolean);
    const groupSegments = segments.slice(1, -1);
    const group = groupSegments.length ? groupSegments.join("/") : "root";
    const kind = meta.kind || "character";
    const id = meta.asset_id || segments[segments.length - 1] || "unknown";
    const archetype = kind === "vfx" ? "vfx" : ((cfg && cfg.spec && cfg.spec.archetype) ? cfg.spec.archetype : "unknown");

    const atlasPages = (meta.atlas_pages || []).map((p) => {
      const pngFile = p.png ? byPath.get(prefix + p.png) : null;
      const webpFile = p.webp ? byPath.get(prefix + p.webp) : null;
      const picked = pngFile || webpFile;
      let url = "";
      if (picked) {
        url = URL.createObjectURL(picked);
        objectUrls.push(url);
      }
      return { page: p.page, w: p.w, h: p.h, url };
    });

    const attachedEffects = [];
    if (Array.isArray(effManifest)) {
      for (const item of effManifest) {
        const effPrefix = prefix + item.path + "/";
        const effMeta = await readFileJson(byPath.get(effPrefix + "metadata.json"));
        if (!effMeta || !effMeta.atlas_pages || !effMeta.atlas_pages.length) continue;
        const p0 = effMeta.atlas_pages[0];
        const mkUrl = (fname) => {
          const f = fname ? byPath.get(effPrefix + fname) : null;
          if (!f) return null;
          const u = URL.createObjectURL(f);
          objectUrls.push(u);
          return u;
        };
        const frontUrl = mkUrl(p0.front_png);
        const backUrl = mkUrl(p0.back_png);
        attachedEffects.push({
          id: item.id,
          trigger: item.trigger,
          split: Boolean(frontUrl && backUrl),
          url: mkUrl(p0.png),
          front_url: frontUrl,
          back_url: backUrl,
          fps: effMeta.fps || 16,
          frames: effMeta.frames || [],
          animations: effMeta.animations || []
        });
      }
    }

    parsed.push({
      id,
      kind,
      group,
      path: dir,
      archetype,
      attached_effects: attachedEffects,
      ok: val ? Boolean(val.ok) : true,
      preview_url: null,
      sprite_size: meta.sprite_size || { w: 64, h: 64 },
      palette_colors: (val && val.palette_colors) || (meta.palette && meta.palette.actual_colors) || 0,
      png_bytes: (val && val.png_bytes) || 0,
      webp_bytes: (val && val.webp_bytes) || 0,
      clipped_frames: (val && val.clipped_frames) || 0,
      disconnected_frames: (val && val.disconnected_frames) || 0,
      framing_warning: val ? val.framing_warning : null,
      connectivity_warning: val ? val.connectivity_warning : null,
      atlas_pages: atlasPages,
      directions: meta.directions || [],
      animations: meta.animations || [],
      frames: meta.frames || []
    });
  }

  parsed.sort((a, b) => a.group.localeCompare(b.group) || a.id.localeCompare(b.id));
  assets = parsed;
  mode = "file";
  renderGrid();
  schedule();
}

groupFilter.addEventListener("change", applyFilters);
archFilter.addEventListener("change", applyFilters);
searchInput.addEventListener("input", applyFilters);
bgSelect.addEventListener("change", applyBg);
zoomSelect.addEventListener("change", applyZoom);
animSelect.addEventListener("change", () => {
  frameTick = 0;
  drawAll();
  schedule();
});
dirSelect.addEventListener("change", () => {
  frameTick = 0;
  drawAll();
  schedule();
});
vfxBtn.addEventListener("click", () => {
  vfxEnabled = !vfxEnabled;
  vfxBtn.textContent = vfxEnabled ? "VFX: Nyala" : "VFX: Mati";
  vfxBtn.classList.toggle("primary", vfxEnabled);
  drawAll();
});
playBtn.addEventListener("click", () => {
  playing = !playing;
  playBtn.textContent = playing ? "Jeda" : "Putar";
  schedule();
});
stepBtn.addEventListener("click", () => {
  playing = false;
  playBtn.textContent = "Putar";
  frameTick += 1;
  drawAll();
  schedule();
});
reloadBtn.addEventListener("click", () => {
  if (mode === "file") {
    dirPicker.click();
  } else {
    loadFromApi();
  }
});
dirPicker.addEventListener("change", (ev) => {
  if (ev.target.files && ev.target.files.length) {
    loadFromDirectoryFiles(ev.target.files);
  }
});

applyZoom();
loadFromApi();
</script>
</body>
</html>
"##
}
