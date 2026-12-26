# pixelsprite

Pure-Rust, deterministic, headless 3D-to-pixel-art monster spritesheet generator.

Given a compact JSON monster blueprint (`MonsterSpec`), `pixelsprite` builds procedural 3D geometry, auto-rigs by bone tags across 4 body archetypes (`biped`, `quadruped`, `flying`, `blob`), rasterizes 2-pass orthographic frames with locked global framing, applies camera-locked 3-tier toon shading, selective 1px outlines, and a global <= 64-color palette, and atomically exports lossless WebP + PNG spritesheets, metadata, validation reports, and an interactive `preview.html`.

## Build

```powershell
cargo build --release
```

Binary output: `target/release/pixelsprite.exe`

## CLI Usage

### Render a Single Monster

```powershell
# Default 64x64, 5 directions, 6 animations (105 frames)
.\target\release\pixelsprite.exe render examples\monsters\imp_biped.json --out output\imp_biped

# Custom size (32|64|128), 8 directions, single dark ink outline, deterministic seed palette shift
.\target\release\pixelsprite.exe render examples\monsters\wolf_quadruped.json --out output\wolf_8dir --size 128 --directions 8 --outline ink --seed 777 --vary-seed
```

### Batch Render with Resume & Gallery

```powershell
# Render all *.json specs in a directory in parallel (rayon), isolated per-asset errors
.\target\release\pixelsprite.exe batch examples\monsters --out output\batch --vary-seed

# Resume an existing batch (skips valid outputs matching effective_hash)
.\target\release\pixelsprite.exe batch examples\monsters --out output\batch --vary-seed --resume
```

### Validate & Schema Export

```powershell
# Validate a blueprint JSON without rendering
.\target\release\pixelsprite.exe validate examples\monsters\bat_flying.json

# Print MonsterSpec JSON Schema (or include a compact example)
.\target\release\pixelsprite.exe schema
.\target\release\pixelsprite.exe schema --example
```

## Output Structure

Each rendered monster directory (`<out>/` for `render`, `<out>/<monster_id>/` for `batch`) contains:

| File | Description |
|---|---|
| `config.json` | Effective `MonsterSpec` and `RenderPreset` used for the render |
| `atlas.png` / `atlas_{page}.png` | Fixed-cell RGBA spritesheet(s) with binary alpha |
| `atlas.webp` / `atlas_{page}.webp` | Lossless WebP spritesheet(s) verified pixel-identical to PNG |
| `metadata.json` | Engine-neutral frame rects, ground pivots, directions, animations, and hashes |
| `palette.png` | Global palette swatch strip (<= 63 opaque colors + transparent index `0`) |
| `validation.json` | Frame count, palette count, PNG/WebP parity, clipping, framing ratio, and timing |
| `preview.html` | Self-contained nearest-neighbor (`1x`–`8x`) sprite previewer |

Batch runs additionally write `batch_report.json` and `index.html` at `<out>/`.

## Measured Release Benchmarks (Stage F)

Measured locally on Windows (`rustc 1.98.1`, `--release`, default preset: `64x64`, 5 directions, 6 animations = 105 frames per monster):

### Single-Monster Renders (`examples/monsters/*.json`)

| Monster | Archetype | Frames | Render + Export (ms) | `atlas.png` (bytes) | `atlas.webp` (bytes) | WebP / PNG | Palette Colors | `idle_height_ratio` |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `imp_biped` | `biped` | 105 | 24 | 145,515 | 76,102 | 52.3% | 24 | 0.765 |
| `wolf_quadruped` | `quadruped` | 105 | 24 | 131,905 | 61,836 | 46.9% | 19 | 0.714 |
| `bat_flying` | `flying` | 105 | 21 | 129,328 | 68,002 | 52.6% | 19 | 0.702 |
| `slime_blob` | `blob` | 105 | 19 | 88,961 | 43,124 | 48.5% | 12 | 0.530 |

### 20-Monster Parallel Batch (`--vary-seed`, 2,100 frames total)

- **Total wall-clock time:** `263 ms` (`20/20` succeeded, `0` failed)
- **Total PNG size:** `2,477,963` bytes
- **Total Lossless WebP size:** `1,253,984` bytes (`50.6%` of PNG)
