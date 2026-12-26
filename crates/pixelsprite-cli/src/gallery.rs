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

fn status_badge(status: BatchStatus) -> (&'static str, &'static str) {
    match status {
        BatchStatus::Succeeded => ("badge-ok", "SUCCEEDED"),
        BatchStatus::Skipped => ("badge-skip", "SKIPPED"),
        BatchStatus::Failed => ("badge-err", "FAILED"),
        BatchStatus::Cancelled => ("badge-warn", "CANCELLED"),
    }
}

fn render_card(entry: &BatchEntry) -> String {
    let (badge_cls, badge_label) = status_badge(entry.status);
    let id_esc = escape_html(&entry.id);
    let file_esc = escape_html(&entry.file);

    match entry.status {
        BatchStatus::Succeeded | BatchStatus::Skipped => {
            let thumb = entry.thumbnail_png.as_deref().unwrap_or("atlas.png");
            let thumb_src = format!("{}/{}", escape_html(&entry.id), escape_html(thumb));
            let preview_href = format!("{}/preview.html", escape_html(&entry.id));
            let png_bytes = entry.png_bytes.unwrap_or(0);
            let webp_bytes = entry.webp_bytes.unwrap_or(0);
            let palette_colors = entry.palette_colors.unwrap_or(0);
            let frame_count = entry.frame_count.unwrap_or(0);
            let archetype = entry
                .archetype
                .as_deref()
                .map(escape_html)
                .unwrap_or_else(|| "unknown".to_string());
            let ratio_pct = if png_bytes > 0 {
                format!("{:.1}%", (webp_bytes as f64 / png_bytes as f64) * 100.0)
            } else {
                "-".to_string()
            };
            let warn_html = match &entry.framing_warning {
                Some(w) => format!(r#"<div class="warn">{}</div>"#, escape_html(w)),
                None => String::new(),
            };

            format!(
                r#"<div class="card">
  <div class="card-head">
    <a class="title" href="{preview_href}">{id_esc}</a>
    <span class="badge {badge_cls}">{badge_label}</span>
  </div>
  <a class="thumb-wrap" href="{preview_href}">
    <img class="thumb" src="{thumb_src}" alt="{id_esc}">
  </a>
  <div class="meta">
    <div>Archetype: <strong>{archetype}</strong></div>
    <div>Frames: <strong>{frame_count}</strong></div>
    <div>Palette: <strong>{palette_colors}</strong></div>
    <div>PNG: <strong>{png_bytes} B</strong></div>
    <div>WebP: <strong>{webp_bytes} B ({ratio_pct})</strong></div>
    <div>Duration: <strong>{} ms</strong></div>
  </div>
  {warn_html}
</div>"#,
                entry.duration_ms
            )
        }
        BatchStatus::Failed | BatchStatus::Cancelled => {
            let err_text = entry
                .error
                .as_deref()
                .map(escape_html)
                .unwrap_or_else(|| "Unknown error".to_string());
            format!(
                r#"<div class="card card-fail">
  <div class="card-head">
    <span class="title">{id_esc}</span>
    <span class="badge {badge_cls}">{badge_label}</span>
  </div>
  <div class="meta">
    <div>File: <strong>{file_esc}</strong></div>
  </div>
  <div class="err-msg">{err_text}</div>
</div>"#
            )
        }
    }
}

pub(crate) fn render_gallery_html(report: &BatchReport) -> String {
    let cards: String = report
        .entries
        .iter()
        .map(render_card)
        .collect::<Vec<_>>()
        .join("\n");

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>pixelsprite batch gallery</title>
<style>
  :root {{
    --bg: #12151c;
    --panel: #1b202b;
    --border: #2c3446;
    --text: #e7ebf5;
    --muted: #98a2b8;
    --accent: #68b5ff;
    --ok: #3fd182;
    --skip: #68b5ff;
    --err: #ff6b6b;
    --warn: #f6c453;
  }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0;
    padding: 24px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    background: var(--bg);
    color: var(--text);
  }}
  .header {{
    max-width: 1280px;
    margin: 0 auto 20px auto;
    padding: 16px 20px;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    display: flex;
    flex-wrap: wrap;
    gap: 16px;
    align-items: center;
    justify-content: space-between;
  }}
  .stats {{
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    font-size: 13px;
    color: var(--muted);
  }}
  .stats strong {{ color: var(--text); }}
  .grid {{
    max-width: 1280px;
    margin: 0 auto;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 16px;
  }}
  .card {{
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }}
  .card-fail {{ border-color: #5c2b33; }}
  .card-head {{
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }}
  .title {{
    color: var(--accent);
    font-weight: 700;
    text-decoration: none;
    overflow: hidden;
    text-overflow: ellipsis;
  }}
  .title:hover {{ text-decoration: underline; }}
  .badge {{
    font-size: 11px;
    padding: 2px 6px;
    border-radius: 4px;
    font-weight: 700;
  }}
  .badge-ok {{ background: rgba(63,209,130,0.16); color: var(--ok); }}
  .badge-skip {{ background: rgba(104,181,255,0.16); color: var(--skip); }}
  .badge-err {{ background: rgba(255,107,107,0.16); color: var(--err); }}
  .badge-warn {{ background: rgba(246,196,83,0.16); color: var(--warn); }}
  .thumb-wrap {{
    display: block;
    height: 128px;
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: 6px;
    background:
      linear-gradient(45deg, #171b24 25%, transparent 25%),
      linear-gradient(-45deg, #171b24 25%, transparent 25%),
      linear-gradient(45deg, transparent 75%, #171b24 75%),
      linear-gradient(-45deg, transparent 75%, #171b24 75%);
    background-size: 16px 16px;
    background-position: 0 0, 0 8px, 8px -8px, -8px 0;
  }}
  .thumb {{
    width: 128px;
    height: 128px;
    object-fit: cover;
    object-position: 0 0;
    image-rendering: pixelated;
    image-rendering: crisp-edges;
  }}
  .meta {{
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px 8px;
    font-size: 12px;
    color: var(--muted);
  }}
  .meta strong {{ color: var(--text); }}
  .warn {{
    font-size: 11px;
    color: var(--warn);
    border-top: 1px solid var(--border);
    padding-top: 6px;
  }}
  .err-msg {{
    font-size: 12px;
    color: var(--err);
    word-break: break-word;
  }}
</style>
</head>
<body>
  <div class="header">
    <div><strong>pixelsprite batch gallery</strong></div>
    <div class="stats">
      <div>Total: <strong>{}</strong></div>
      <div>Succeeded: <strong>{}</strong></div>
      <div>Skipped: <strong>{}</strong></div>
      <div>Failed: <strong>{}</strong></div>
      <div>Cancelled: <strong>{}</strong></div>
      <div>Elapsed: <strong>{} ms</strong></div>
    </div>
  </div>
  <div class="grid">
{cards}
  </div>
</body>
</html>
"#,
        report.total,
        report.succeeded,
        report.skipped,
        report.failed,
        report.cancelled,
        report.total_duration_ms
    )
}
