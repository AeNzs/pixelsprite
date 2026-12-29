use std::collections::BTreeMap;

use crate::batch::{BatchEntry, BatchReport, BatchStatus};

fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

fn escape_inline_json(json: &str) -> String {
    json.replace("</", "<\\/")
}

fn status_badge(status: BatchStatus) -> (&'static str, &'static str) {
    match status {
        BatchStatus::Succeeded => ("badge-ok", "OK"),
        BatchStatus::Skipped => ("badge-skip", "SKIP"),
        BatchStatus::Failed => ("badge-err", "FAIL"),
        BatchStatus::Cancelled => ("badge-warn", "CANCEL"),
    }
}

fn render_card(entry: &BatchEntry) -> String {
    let (badge_cls, badge_label) = status_badge(entry.status);
    let id_esc = escape_html(&entry.id);
    let id_lower = escape_html(&entry.id.to_ascii_lowercase());
    let file_esc = escape_html(&entry.file);

    match entry.status {
        BatchStatus::Succeeded | BatchStatus::Skipped => {
            let preview_href = format!("{}/preview.html", escape_html(&entry.id));
            let webp_kb = entry.webp_bytes.unwrap_or(0) as f64 / 1024.0;
            let palette_colors = entry.palette_colors.unwrap_or(0);
            let archetype = entry
                .archetype
                .as_deref()
                .map(escape_html)
                .unwrap_or_else(|| "unknown".to_string());
            let warn_html = match &entry.framing_warning {
                Some(w) => format!(r#"<div class="warn">{}</div>"#, escape_html(w)),
                None => String::new(),
            };

            format!(
                r#"<a class="card" href="{preview_href}" data-id="{id_esc}" data-name="{id_lower}" data-arch="{archetype}">
  <div class="stage bg-forest">
    <canvas class="sprite-canvas" width="128" height="128" data-monster="{id_esc}"></canvas>
    <span class="badge {badge_cls}">{badge_label}</span>
  </div>
  <div class="card-body">
    <div class="title">{id_esc}</div>
    <div class="sub">{archetype} · {palette_colors} warna · {webp_kb:.1} KB WebP</div>
    {warn_html}
  </div>
</a>"#
            )
        }
        BatchStatus::Failed | BatchStatus::Cancelled => {
            let err_text = entry
                .error
                .as_deref()
                .map(escape_html)
                .unwrap_or_else(|| "Unknown error".to_string());
            format!(
                r#"<div class="card card-fail" data-id="{id_esc}" data-name="{id_lower}" data-arch="failed">
  <div class="card-body">
    <div class="fail-head">
      <span class="title">{id_esc}</span>
      <span class="badge {badge_cls}">{badge_label}</span>
    </div>
    <div class="sub">File: {file_esc}</div>
    <div class="err-msg">{err_text}</div>
  </div>
</div>"#
            )
        }
    }
}

pub(crate) fn render_gallery_html(
    report: &BatchReport,
    meta_map: &BTreeMap<String, serde_json::Value>,
) -> String {
    let cards: String = report
        .entries
        .iter()
        .map(render_card)
        .collect::<Vec<_>>()
        .join("\n");

    let meta_json = serde_json::to_string(meta_map).unwrap_or_else(|_| "{}".to_string());
    let meta_escaped = escape_inline_json(&meta_json);

    format!(
        r#"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<title>Bestiarium — pixelsprite</title>
<style>
  :root {{
    --bg: #0f131b;
    --panel: #181e29;
    --panel-alt: #1f2736;
    --border: #2c3548;
    --text: #eef1f7;
    --muted: #9aa5ba;
    --accent: #70b7ff;
    --ok: #3fd182;
    --skip: #68b5ff;
    --err: #ff6b6b;
    --warn: #f6c453;
  }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0;
    padding: 20px 24px 36px;
    font-family: system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
    background: var(--bg);
    color: var(--text);
  }}
  .wrap {{
    max-width: 1320px;
    margin: 0 auto;
  }}
  .topbar {{
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 14px;
  }}
  h1 {{
    margin: 0;
    font-size: 26px;
    letter-spacing: -0.02em;
  }}
  .stats {{
    font-size: 13px;
    color: var(--muted);
  }}
  .stats strong {{ color: var(--text); }}
  .toolbar {{
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 12px 14px;
    display: flex;
    flex-wrap: wrap;
    gap: 10px 12px;
    align-items: flex-end;
    margin-bottom: 18px;
  }}
  .ctrl {{
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11px;
    color: var(--muted);
  }}
  .ctrl.grow {{ flex: 1 1 200px; }}
  select, input, button {{
    background: #11151e;
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 7px 10px;
    font-size: 13px;
    font-family: inherit;
  }}
  button {{
    cursor: pointer;
    font-weight: 600;
  }}
  button:hover {{ border-color: var(--accent); }}
  button.primary {{
    background: #d8c8a8;
    color: #181a1f;
    border-color: #d8c8a8;
  }}
  .grid {{
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 14px;
  }}
  .card {{
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 10px;
    overflow: hidden;
    text-decoration: none;
    color: inherit;
    display: flex;
    flex-direction: column;
    transition: border-color 0.12s ease, transform 0.12s ease;
  }}
  .card:hover {{
    border-color: var(--accent);
    transform: translateY(-2px);
  }}
  .card.hidden {{ display: none; }}
  .card-fail {{ border-color: #5c2b33; }}
  .stage {{
    position: relative;
    height: 156px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-bottom: 1px solid var(--border);
  }}
  .bg-forest {{
    background: linear-gradient(180deg, #2d4331 0%, #3d5a3b 64%, #2a3d28 100%);
  }}
  .bg-dark {{
    background: radial-gradient(circle at 50% 62%, #242b3d 0%, #11151d 78%);
  }}
  .bg-snow {{
    background: linear-gradient(180deg, #8aa0b8 0%, #c8d6e5 64%, #9bb1c7 100%);
  }}
  .bg-check {{
    background:
      linear-gradient(45deg, #1b202b 25%, transparent 25%),
      linear-gradient(-45deg, #1b202b 25%, transparent 25%),
      linear-gradient(45deg, transparent 75%, #1b202b 75%),
      linear-gradient(-45deg, transparent 75%, #1b202b 75%);
    background-size: 16px 16px;
    background-position: 0 0, 0 8px, 8px -8px, -8px 0;
  }}
  canvas {{
    width: 128px;
    height: 128px;
    image-rendering: pixelated;
    image-rendering: crisp-edges;
  }}
  .badge {{
    position: absolute;
    top: 8px;
    right: 8px;
    font-size: 10px;
    padding: 2px 6px;
    border-radius: 4px;
    font-weight: 700;
    letter-spacing: 0.04em;
    background: rgba(15, 19, 27, 0.72);
  }}
  .badge-ok {{ color: var(--ok); }}
  .badge-skip {{ color: var(--skip); }}
  .badge-err {{ color: var(--err); }}
  .badge-warn {{ color: var(--warn); }}
  .card-body {{
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }}
  .fail-head {{
    display: flex;
    justify-content: space-between;
    align-items: center;
  }}
  .fail-head .badge {{ position: static; }}
  .title {{
    font-weight: 700;
    font-size: 15px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }}
  .sub {{
    font-size: 12px;
    color: var(--muted);
  }}
  .warn {{
    font-size: 11px;
    color: var(--warn);
    margin-top: 2px;
  }}
  .err-msg {{
    font-size: 12px;
    color: var(--err);
    word-break: break-word;
    margin-top: 4px;
  }}
  .footer-note {{
    margin-top: 14px;
    font-size: 12px;
    color: var(--muted);
  }}
</style>
</head>
<body>
<div class="wrap">
  <div class="topbar">
    <h1>Bestiarium</h1>
    <div class="stats">
      <strong>{}</strong> monster · <strong>{}</strong> sukses · <strong>{}</strong> skip · <strong>{}</strong> gagal · <strong>{} ms</strong>
    </div>
  </div>
  <div class="toolbar">
    <label class="ctrl">Arketipe
      <select id="archFilter">
        <option value="all">Semua arketipe</option>
        <option value="biped">Biped</option>
        <option value="quadruped">Quadruped</option>
        <option value="flying">Flying</option>
        <option value="blob">Blob</option>
      </select>
    </label>
    <label class="ctrl grow">Nama monster
      <input id="searchInput" type="search" placeholder="Cari monster...">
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
    <button id="playBtn" class="primary" type="button">Jeda</button>
    <button id="stepBtn" type="button">+1 bingkai</button>
  </div>
  <div id="grid" class="grid">
{cards}
  </div>
  <div class="footer-note">Klik monster untuk membuka preview detail, zoom 1x–8x, dan strip palet.</div>
</div>
<script>
const MONSTER_META = {meta_escaped};

const archFilter = document.getElementById("archFilter");
const searchInput = document.getElementById("searchInput");
const animSelect = document.getElementById("animSelect");
const dirSelect = document.getElementById("dirSelect");
const bgSelect = document.getElementById("bgSelect");
const playBtn = document.getElementById("playBtn");
const stepBtn = document.getElementById("stepBtn");
const cards = Array.from(document.querySelectorAll(".card"));
const canvases = Array.from(document.querySelectorAll("canvas.sprite-canvas"));

const atlasCache = new Map();
for (const [id, meta] of Object.entries(MONSTER_META)) {{
  const pages = new Map();
  for (const p of (meta.atlas_pages || [])) {{
    const img = new Image();
    const fallbackSrc = id + "/" + p.png;
    let triedFallback = false;
    img.onload = () => drawAll();
    img.onerror = () => {{
      if (!triedFallback && p.data_uri) {{
        triedFallback = true;
        img.src = fallbackSrc;
      }}
    }};
    img.src = p.data_uri || fallbackSrc;
    pages.set(p.page, img);
  }}
  atlasCache.set(id, pages);
}}

let playing = true;
let frameTick = 0;
let timerId = null;

function applyFilters() {{
  const arch = archFilter.value;
  const q = searchInput.value.trim().toLowerCase();
  for (const card of cards) {{
    const matchArch = arch === "all" || card.dataset.arch === arch;
    const matchName = !q || (card.dataset.name || "").includes(q);
    card.classList.toggle("hidden", !(matchArch && matchName));
  }}
}}

function applyBg() {{
  const cls = "stage " + bgSelect.value;
  for (const st of document.querySelectorAll(".stage")) {{
    st.className = cls;
  }}
}}

function getFrameList(meta, animName, dirName) {{
  const frames = (meta.frames || []).filter((f) => f.animation === animName && f.direction === dirName);
  if (frames.length) return frames.sort((a, b) => a.frame_index - b.frame_index);
  const fallback = (meta.frames || []).filter((f) => f.animation === animName);
  return fallback.sort((a, b) => a.frame_index - b.frame_index);
}}

function drawOne(canvas) {{
  const id = canvas.dataset.monster;
  const meta = MONSTER_META[id];
  if (!meta) return;
  const list = getFrameList(meta, animSelect.value, dirSelect.value);
  if (!list.length) return;
  const frame = list[frameTick % list.length];
  const pages = atlasCache.get(id);
  const img = pages ? pages.get(frame.page) : null;
  const ctx = canvas.getContext("2d");
  ctx.imageSmoothingEnabled = false;
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  if (img && img.complete && img.naturalWidth > 0) {{
    ctx.drawImage(
      img,
      frame.rect.x, frame.rect.y, frame.rect.w, frame.rect.h,
      0, 0, canvas.width, canvas.height
    );
  }}
}}

function drawAll() {{
  for (const c of canvases) drawOne(c);
}}

function currentDurationMs() {{
  const anim = animSelect.value;
  for (const meta of Object.values(MONSTER_META)) {{
    const found = (meta.animations || []).find((a) => a.name === anim);
    if (found && found.frame_durations_ms && found.frame_durations_ms.length) {{
      return found.frame_durations_ms[frameTick % found.frame_durations_ms.length] || 160;
    }}
  }}
  return 160;
}}

function schedule() {{
  if (timerId !== null) {{
    clearTimeout(timerId);
    timerId = null;
  }}
  if (!playing) return;
  timerId = setTimeout(() => {{
    frameTick += 1;
    drawAll();
    schedule();
  }}, currentDurationMs());
}}

archFilter.addEventListener("change", applyFilters);
searchInput.addEventListener("input", applyFilters);
bgSelect.addEventListener("change", applyBg);
animSelect.addEventListener("change", () => {{
  frameTick = 0;
  drawAll();
  schedule();
}});
dirSelect.addEventListener("change", () => {{
  frameTick = 0;
  drawAll();
  schedule();
}});
playBtn.addEventListener("click", () => {{
  playing = !playing;
  playBtn.textContent = playing ? "Jeda" : "Putar";
  schedule();
}});
stepBtn.addEventListener("click", () => {{
  playing = false;
  playBtn.textContent = "Putar";
  frameTick += 1;
  drawAll();
  schedule();
}});

drawAll();
schedule();
</script>
</body>
</html>
"#,
        report.total, report.succeeded, report.skipped, report.failed, report.total_duration_ms
    )
}
