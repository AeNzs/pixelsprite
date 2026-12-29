use std::collections::BTreeMap;

fn escape_inline_json(json: &str) -> String {
    json.replace("</", "<\\/")
}

pub(crate) fn render_preview_html(
    metadata_json: &str,
    validation_json: &str,
    atlas_data_uris: &BTreeMap<u32, String>,
    palette_data_uri: &str,
) -> String {
    let meta_escaped = escape_inline_json(metadata_json);
    let val_escaped = escape_inline_json(validation_json);
    let uris_json = serde_json::to_string(atlas_data_uris).unwrap_or_else(|_| "{}".to_string());
    let uris_escaped = escape_inline_json(&uris_json);
    let pal_escaped = escape_inline_json(palette_data_uri);

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>pixelsprite preview</title>
<style>
  :root {{
    --bg: #16181f;
    --panel: #20242f;
    --border: #32384a;
    --text: #e6e9f2;
    --muted: #9aa3b8;
    --accent: #68b5ff;
    --ok: #4dd488;
    --err: #ff6b6b;
  }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0;
    padding: 20px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    background: var(--bg);
    color: var(--text);
  }}
  .wrap {{
    max-width: 960px;
    margin: 0 auto;
    display: grid;
    gap: 16px;
  }}
  .card {{
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 16px;
  }}
  .controls {{
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
  }}
  select, button {{
    background: #141720;
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 6px 10px;
    font-family: inherit;
    font-size: 13px;
    cursor: pointer;
  }}
  button.active {{
    border-color: var(--accent);
    color: var(--accent);
  }}
  .stage {{
    display: flex;
    justify-content: center;
    align-items: center;
    min-height: 280px;
    background:
      linear-gradient(45deg, #1b1f29 25%, transparent 25%),
      linear-gradient(-45deg, #1b1f29 25%, transparent 25%),
      linear-gradient(45deg, transparent 75%, #1b1f29 75%),
      linear-gradient(-45deg, transparent 75%, #1b1f29 75%);
    background-size: 16px 16px;
    background-position: 0 0, 0 8px, 8px -8px, -8px 0;
    border: 1px solid var(--border);
    border-radius: 6px;
    overflow: auto;
    padding: 16px;
  }}
  .stage.bg-check {{
    background:
      linear-gradient(45deg, #1b1f29 25%, transparent 25%),
      linear-gradient(-45deg, #1b1f29 25%, transparent 25%),
      linear-gradient(45deg, transparent 75%, #1b1f29 75%),
      linear-gradient(-45deg, transparent 75%, #1b1f29 75%);
    background-size: 16px 16px;
    background-position: 0 0, 0 8px, 8px -8px, -8px 0;
  }}
  .stage.bg-dark {{
    background: radial-gradient(circle at 50% 62%, #232a3b 0%, #11151d 75%);
  }}
  .stage.bg-forest {{
    background: linear-gradient(180deg, #2d4331 0%, #3d5a3b 62%, #2b3f29 100%);
  }}
  .stage.bg-snow {{
    background: linear-gradient(180deg, #8aa0b8 0%, #c8d6e5 62%, #9eb3c9 100%);
  }}
  canvas {{
    image-rendering: pixelated;
    image-rendering: crisp-edges;
  }}
  .palette-img {{
    image-rendering: pixelated;
    image-rendering: crisp-edges;
    height: 24px;
    border: 1px solid var(--border);
    background: #111;
  }}
  .meta-grid {{
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: 8px;
    font-size: 13px;
    color: var(--muted);
  }}
  .meta-grid strong {{ color: var(--text); }}
  .status-ok {{ color: var(--ok); }}
  .status-err {{ color: var(--err); }}
</style>
</head>
<body>
<div class="wrap">
  <div class="card">
    <h2 id="title" style="margin:0 0 12px 0;">pixelsprite preview</h2>
    <div class="controls">
      <label>Anim <select id="animSelect"></select></label>
      <label>Dir <select id="dirSelect"></select></label>
      <label>Latar <select id="bgSelect">
        <option value="bg-check">Checkerboard</option>
        <option value="bg-dark">Gelap</option>
        <option value="bg-forest">Hutan</option>
        <option value="bg-snow">Salju</option>
      </select></label>
      <button id="playBtn" type="button">Pause</button>
      <button id="prevBtn" type="button">Prev</button>
      <button id="nextBtn" type="button">Next</button>
      <span>Zoom:</span>
      <button class="zoom-btn" data-zoom="1" type="button">1x</button>
      <button class="zoom-btn" data-zoom="2" type="button">2x</button>
      <button class="zoom-btn active" data-zoom="4" type="button">4x</button>
      <button class="zoom-btn" data-zoom="8" type="button">8x</button>
      <span id="frameInfo" style="margin-left:auto;color:var(--muted);"></span>
    </div>
  </div>
  <div id="stage" class="card stage bg-check">
    <canvas id="canvas"></canvas>
  </div>
  <div class="card">
    <div style="margin-bottom:10px;">
      <div style="margin-bottom:6px;font-size:13px;color:var(--muted);">Palette</div>
      <img id="paletteImg" class="palette-img" src="{pal_escaped}" alt="palette">
    </div>
    <div id="summary" class="meta-grid"></div>
  </div>
</div>
<script>
const METADATA = {meta_escaped};
const VALIDATION = {val_escaped};
const ATLAS_DATA_URIS = {uris_escaped};

const titleEl = document.getElementById("title");
const animSelect = document.getElementById("animSelect");
const dirSelect = document.getElementById("dirSelect");
const bgSelect = document.getElementById("bgSelect");
const stageEl = document.getElementById("stage");
const playBtn = document.getElementById("playBtn");
const prevBtn = document.getElementById("prevBtn");
const nextBtn = document.getElementById("nextBtn");
const frameInfo = document.getElementById("frameInfo");
const canvas = document.getElementById("canvas");
const ctx = canvas.getContext("2d");
const summaryEl = document.getElementById("summary");

titleEl.textContent = "pixelsprite preview: " + METADATA.asset_id;

const atlasPages = METADATA.atlas_pages || [];
const pageImages = new Map();
for (const pageInfo of atlasPages) {{
  const img = new Image();
  const dataUri = ATLAS_DATA_URIS[String(pageInfo.page)];
  let triedFallback = false;
  img.onload = () => draw();
  img.onerror = () => {{
    if (!triedFallback && dataUri) {{
      triedFallback = true;
      img.src = pageInfo.png;
    }}
  }};
  img.src = dataUri || pageInfo.png;
  pageImages.set(pageInfo.page, img);
}}

for (const a of METADATA.animations) {{
  const opt = document.createElement("option");
  opt.value = a.name;
  opt.textContent = a.name;
  animSelect.appendChild(opt);
}}
for (const d of METADATA.directions) {{
  const opt = document.createElement("option");
  opt.value = d.name;
  opt.textContent = d.name + " (" + d.yaw_deg + "°)";
  dirSelect.appendChild(opt);
}}
if (METADATA.directions.some((d) => d.name === "front_diag")) {{
  dirSelect.value = "front_diag";
}}
bgSelect.addEventListener("change", () => {{
  stageEl.className = "card stage " + bgSelect.value;
}});

let zoom = 4;
let playing = true;
let currentFrameIdx = 0;
let timerId = null;

function currentFrames() {{
  const anim = animSelect.value;
  const dir = dirSelect.value;
  return METADATA.frames
    .filter((f) => f.animation === anim && f.direction === dir)
    .sort((a, b) => a.frame_index - b.frame_index);
}}

function currentAnimMeta() {{
  return METADATA.animations.find((a) => a.name === animSelect.value) || METADATA.animations[0];
}}

function draw() {{
  const list = currentFrames();
  if (!list.length) return;
  if (currentFrameIdx >= list.length) currentFrameIdx = 0;
  const frame = list[currentFrameIdx];
  const pageMeta = atlasPages.find((p) => p.page === frame.page) || atlasPages[frame.page];
  const img = pageMeta ? pageImages.get(pageMeta.page) : null;

  const w = METADATA.sprite_size.w;
  const h = METADATA.sprite_size.h;
  canvas.width = w * zoom;
  canvas.height = h * zoom;
  ctx.imageSmoothingEnabled = false;
  ctx.clearRect(0, 0, canvas.width, canvas.height);

  if (img && img.complete && img.naturalWidth > 0) {{
    ctx.drawImage(
      img,
      frame.rect.x,
      frame.rect.y,
      frame.rect.w,
      frame.rect.h,
      0,
      0,
      canvas.width,
      canvas.height
    );
  }}
  frameInfo.textContent = "frame " + (currentFrameIdx + 1) + "/" + list.length + " (page " + frame.page + ")";
}}

function scheduleNext() {{
  if (timerId !== null) {{
    clearTimeout(timerId);
    timerId = null;
  }}
  if (!playing) return;
  const animMeta = currentAnimMeta();
  const list = currentFrames();
  if (!list.length || !animMeta) return;
  const durations = animMeta.frame_durations_ms || [];
  const ms = durations[currentFrameIdx] || durations[0] || 150;
  timerId = setTimeout(() => {{
    currentFrameIdx = (currentFrameIdx + 1) % list.length;
    draw();
    scheduleNext();
  }}, ms);
}}

animSelect.addEventListener("change", () => {{
  currentFrameIdx = 0;
  draw();
  scheduleNext();
}});
dirSelect.addEventListener("change", () => {{
  currentFrameIdx = 0;
  draw();
  scheduleNext();
}});
playBtn.addEventListener("click", () => {{
  playing = !playing;
  playBtn.textContent = playing ? "Pause" : "Play";
  scheduleNext();
}});
prevBtn.addEventListener("click", () => {{
  const list = currentFrames();
  if (!list.length) return;
  playing = false;
  playBtn.textContent = "Play";
  currentFrameIdx = (currentFrameIdx - 1 + list.length) % list.length;
  draw();
  scheduleNext();
}});
nextBtn.addEventListener("click", () => {{
  const list = currentFrames();
  if (!list.length) return;
  playing = false;
  playBtn.textContent = "Play";
  currentFrameIdx = (currentFrameIdx + 1) % list.length;
  draw();
  scheduleNext();
}});
for (const btn of document.querySelectorAll(".zoom-btn")) {{
  btn.addEventListener("click", () => {{
    zoom = Number(btn.dataset.zoom) || 4;
    for (const b of document.querySelectorAll(".zoom-btn")) b.classList.remove("active");
    btn.classList.add("active");
    draw();
  }});
}}

const statusClass = VALIDATION.ok ? "status-ok" : "status-err";
const items = [
  ["Status", '<span class="' + statusClass + '">' + (VALIDATION.ok ? "OK" : "FAILED") + "</span>"],
  ["Frames", VALIDATION.frame_count + " / " + VALIDATION.expected_frame_count],
  ["Palette", VALIDATION.palette_colors + " / " + METADATA.palette.max_colors],
  ["PNG/WebP Parity", String(VALIDATION.png_webp_parity)],
  ["PNG Bytes", String(VALIDATION.png_bytes)],
  ["WebP Bytes", String(VALIDATION.webp_bytes)],
  ["Pages", String(atlasPages.length)],
  ["Warning", VALIDATION.framing_warning || "none"]
];
summaryEl.innerHTML = items.map(([k, v]) => "<div>" + k + ": <strong>" + v + "</strong></div>").join("");

draw();
scheduleNext();
</script>
</body>
</html>
"#
    )
}
