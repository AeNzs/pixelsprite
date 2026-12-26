use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

use anyhow::{bail, Context, Result};
use pixelsprite_core::{Archetype, RenderPreset};
use pixelsprite_export::ValidationReport;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::gallery::render_gallery_html;
use crate::pipeline::{load_spec, prepare_render_spec, render_single_spec};

static FILE_ATOMIC_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum BatchStatus {
    Succeeded,
    Skipped,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct BatchEntry {
    pub(crate) id: String,
    pub(crate) file: String,
    pub(crate) status: BatchStatus,
    pub(crate) archetype: Option<String>,
    pub(crate) effective_hash: Option<String>,
    pub(crate) frame_count: Option<usize>,
    pub(crate) palette_colors: Option<usize>,
    pub(crate) png_bytes: Option<u64>,
    pub(crate) webp_bytes: Option<u64>,
    pub(crate) thumbnail_png: Option<String>,
    pub(crate) framing_warning: Option<String>,
    pub(crate) duration_ms: u64,
    pub(crate) error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct BatchReport {
    pub(crate) total: usize,
    pub(crate) succeeded: usize,
    pub(crate) skipped: usize,
    pub(crate) failed: usize,
    pub(crate) cancelled: bool,
    pub(crate) total_duration_ms: u64,
    pub(crate) entries: Vec<BatchEntry>,
}

#[derive(Deserialize)]
struct ResumeMetadata {
    effective_hash: String,
    #[serde(default)]
    atlas_pages: Vec<ResumeAtlasPage>,
}

#[derive(Deserialize)]
struct ResumeAtlasPage {
    png: String,
}

fn archetype_name(arch: Archetype) -> &'static str {
    match arch {
        Archetype::Biped => "biped",
        Archetype::Quadruped => "quadruped",
        Archetype::Flying => "flying",
        Archetype::Blob => "blob",
    }
}

fn collect_sorted_json_files(input_dir: &Path) -> Result<Vec<PathBuf>> {
    if !input_dir.is_dir() {
        bail!(
            "input directory '{}' does not exist or is not a directory",
            input_dir.display()
        );
    }

    let mut files = Vec::new();
    for entry_res in fs::read_dir(input_dir)
        .with_context(|| format!("failed to read directory '{}'", input_dir.display()))?
    {
        let entry = entry_res?;
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("json") {
            files.push(path);
        }
    }

    files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    Ok(files)
}

fn write_file_atomic(target: &Path, bytes: &[u8]) -> Result<()> {
    let parent = target
        .parent()
        .context("target file has no parent directory")?;
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .context("target filename is not valid UTF-8")?;
    let seq = FILE_ATOMIC_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let tmp_path = parent.join(format!(".tmp_{name}_{pid}_{seq}"));

    if let Err(err) = fs::write(&tmp_path, bytes) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err).with_context(|| format!("failed to write '{}'", tmp_path.display()));
    }

    if let Err(err) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err).with_context(|| format!("failed to replace '{}'", target.display()));
    }

    Ok(())
}

fn try_resume_existing(
    asset_dir: &Path,
    expected_hash: &str,
) -> Option<(ValidationReport, Option<String>)> {
    let meta_path = asset_dir.join("metadata.json");
    let val_path = asset_dir.join("validation.json");

    let meta_raw = fs::read_to_string(meta_path).ok()?;
    let val_raw = fs::read_to_string(val_path).ok()?;

    let meta: ResumeMetadata = serde_json::from_str(&meta_raw).ok()?;
    if meta.effective_hash != expected_hash {
        return None;
    }

    let val: ValidationReport = serde_json::from_str(&val_raw).ok()?;
    if !val.ok {
        return None;
    }

    let thumb = meta.atlas_pages.first().map(|p| p.png.clone());
    Some((val, thumb))
}

fn process_one_file(
    path: &Path,
    out_dir: &Path,
    preset: &RenderPreset,
    resume: bool,
    cancel_flag: &AtomicBool,
) -> BatchEntry {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown.json")
        .to_string();
    let fallback_id = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string();

    if cancel_flag.load(Ordering::Relaxed) {
        return BatchEntry {
            id: fallback_id,
            file: file_name,
            status: BatchStatus::Cancelled,
            archetype: None,
            effective_hash: None,
            frame_count: None,
            palette_colors: None,
            png_bytes: None,
            webp_bytes: None,
            thumbnail_png: None,
            framing_warning: None,
            duration_ms: 0,
            error: Some("cancelled".to_string()),
        };
    }

    let spec = match load_spec(path) {
        Ok(s) => s,
        Err(err) => {
            return BatchEntry {
                id: fallback_id,
                file: file_name,
                status: BatchStatus::Failed,
                archetype: None,
                effective_hash: None,
                frame_count: None,
                palette_colors: None,
                png_bytes: None,
                webp_bytes: None,
                thumbnail_png: None,
                framing_warning: None,
                duration_ms: 0,
                error: Some(format!("{err:#}")),
            };
        }
    };

    let arch = archetype_name(spec.archetype).to_string();
    let asset_out_dir = out_dir.join(&spec.id);

    if resume {
        if let Ok((_, expected_hash)) = prepare_render_spec(&spec, preset) {
            if let Some((val, thumb)) = try_resume_existing(&asset_out_dir, &expected_hash) {
                return BatchEntry {
                    id: spec.id,
                    file: file_name,
                    status: BatchStatus::Skipped,
                    archetype: Some(arch),
                    effective_hash: Some(expected_hash),
                    frame_count: Some(val.frame_count),
                    palette_colors: Some(val.palette_colors),
                    png_bytes: Some(val.png_bytes),
                    webp_bytes: Some(val.webp_bytes),
                    thumbnail_png: thumb,
                    framing_warning: val.framing_warning,
                    duration_ms: 0,
                    error: None,
                };
            }
        }
    }

    let start = Instant::now();
    match render_single_spec(&spec, preset, &asset_out_dir) {
        Ok(res) => {
            let hash = prepare_render_spec(&spec, preset).map(|(_, h)| h).ok();
            let thumb = fs::read_to_string(&res.metadata_path)
                .ok()
                .and_then(|raw| serde_json::from_str::<ResumeMetadata>(&raw).ok())
                .and_then(|m| m.atlas_pages.into_iter().next().map(|p| p.png));
            BatchEntry {
                id: spec.id,
                file: file_name,
                status: BatchStatus::Succeeded,
                archetype: Some(arch),
                effective_hash: hash,
                frame_count: Some(res.validation.frame_count),
                palette_colors: Some(res.validation.palette_colors),
                png_bytes: Some(res.validation.png_bytes),
                webp_bytes: Some(res.validation.webp_bytes),
                thumbnail_png: thumb,
                framing_warning: res.validation.framing_warning,
                duration_ms: start.elapsed().as_millis() as u64,
                error: None,
            }
        }
        Err(err) => BatchEntry {
            id: spec.id,
            file: file_name,
            status: BatchStatus::Failed,
            archetype: Some(arch),
            effective_hash: None,
            frame_count: None,
            palette_colors: None,
            png_bytes: None,
            webp_bytes: None,
            thumbnail_png: None,
            framing_warning: None,
            duration_ms: start.elapsed().as_millis() as u64,
            error: Some(format!("{err:#}")),
        },
    }
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(char::from(TABLE[((n >> 18) & 0x3f) as usize]));
        out.push(char::from(TABLE[((n >> 12) & 0x3f) as usize]));
        if chunk.len() > 1 {
            out.push(char::from(TABLE[((n >> 6) & 0x3f) as usize]));
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(char::from(TABLE[(n & 0x3f) as usize]));
        } else {
            out.push('=');
        }
    }
    out
}

fn load_page_data_uri(asset_dir: &Path, page: &serde_json::Value) -> Option<String> {
    if let Some(webp_name) = page.get("webp").and_then(|v| v.as_str()) {
        if let Ok(bytes) = fs::read(asset_dir.join(webp_name)) {
            return Some(format!("data:image/webp;base64,{}", encode_base64(&bytes)));
        }
    }
    if let Some(png_name) = page.get("png").and_then(|v| v.as_str()) {
        if let Ok(bytes) = fs::read(asset_dir.join(png_name)) {
            return Some(format!("data:image/png;base64,{}", encode_base64(&bytes)));
        }
    }
    None
}

fn collect_gallery_metadata(
    out_dir: &Path,
    entries: &[BatchEntry],
) -> std::collections::BTreeMap<String, serde_json::Value> {
    let valid_count = entries
        .iter()
        .filter(|e| matches!(e.status, BatchStatus::Succeeded | BatchStatus::Skipped))
        .count();
    let inline_assets = valid_count <= 40;

    let mut map = std::collections::BTreeMap::new();
    for entry in entries {
        if !matches!(entry.status, BatchStatus::Succeeded | BatchStatus::Skipped) {
            continue;
        }
        let asset_dir = out_dir.join(&entry.id);
        let meta_path = asset_dir.join("metadata.json");
        let Ok(raw) = fs::read_to_string(&meta_path) else {
            continue;
        };
        let Ok(full) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let mut atlas_pages = full["atlas_pages"].clone();
        if inline_assets {
            if let Some(pages_arr) = atlas_pages.as_array_mut() {
                for page in pages_arr.iter_mut() {
                    if let Some(uri) = load_page_data_uri(&asset_dir, page) {
                        if let Some(obj) = page.as_object_mut() {
                            obj.insert("data_uri".to_string(), serde_json::Value::String(uri));
                        }
                    }
                }
            }
        }
        let compact = serde_json::json!({
            "sprite_size": full["sprite_size"],
            "atlas_pages": atlas_pages,
            "animations": full["animations"],
            "directions": full["directions"],
            "frames": full["frames"],
        });
        map.insert(entry.id.clone(), compact);
    }
    map
}

pub(crate) fn run_batch(
    input_dir: &Path,
    out_dir: &Path,
    preset: &RenderPreset,
    resume: bool,
    jobs: Option<usize>,
) -> Result<BatchReport> {
    let files = collect_sorted_json_files(input_dir)?;
    fs::create_dir_all(out_dir)
        .with_context(|| format!("failed to create output directory '{}'", out_dir.display()))?;

    let cancel_flag = Arc::new(AtomicBool::new(false));
    let cancel_handler = Arc::clone(&cancel_flag);
    ctrlc::set_handler(move || {
        cancel_handler.store(true, Ordering::SeqCst);
    })
    .context("failed to install Ctrl+C handler")?;

    let total = files.len();
    let done_count = AtomicUsize::new(0);

    let mut builder = rayon::ThreadPoolBuilder::new();
    if let Some(n) = jobs {
        if n == 0 {
            bail!("--jobs must be >= 1");
        }
        builder = builder.num_threads(n);
    }
    let pool = builder
        .build()
        .context("failed to initialize rayon thread pool")?;

    let batch_start = Instant::now();
    let entries: Vec<BatchEntry> = pool.install(|| {
        files
            .par_iter()
            .map(|path| {
                let entry = process_one_file(path, out_dir, preset, resume, &cancel_flag);
                let done = done_count.fetch_add(1, Ordering::Relaxed) + 1;
                let status_str = match entry.status {
                    BatchStatus::Succeeded => "ok",
                    BatchStatus::Skipped => "skipped",
                    BatchStatus::Failed => "failed",
                    BatchStatus::Cancelled => "cancelled",
                };
                eprintln!("[{done}/{total}] {} ({status_str})", entry.id);
                entry
            })
            .collect()
    });

    let total_duration_ms = batch_start.elapsed().as_millis() as u64;
    let mut succeeded = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;
    let mut any_cancelled = cancel_flag.load(Ordering::SeqCst);

    for entry in &entries {
        match entry.status {
            BatchStatus::Succeeded => succeeded += 1,
            BatchStatus::Skipped => skipped += 1,
            BatchStatus::Failed => failed += 1,
            BatchStatus::Cancelled => any_cancelled = true,
        }
    }

    let report = BatchReport {
        total,
        succeeded,
        skipped,
        failed,
        cancelled: any_cancelled,
        total_duration_ms,
        entries,
    };

    let report_json =
        serde_json::to_string_pretty(&report).context("failed to serialize batch_report.json")?;
    write_file_atomic(&out_dir.join("batch_report.json"), report_json.as_bytes())?;

    let gallery_meta = collect_gallery_metadata(out_dir, &report.entries);
    let gallery_html = render_gallery_html(&report, &gallery_meta);
    write_file_atomic(&out_dir.join("index.html"), gallery_html.as_bytes())?;

    if any_cancelled {
        bail!("batch cancelled by Ctrl+C");
    }

    Ok(report)
}
