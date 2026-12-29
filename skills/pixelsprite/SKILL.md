---
name: pixelsprite
description: Use when generating, editing, validating, or previewing deterministic 2D pixel-art game assets with pixelsprite — including 3D-to-pixel monsters, NPCs, bosses/dragons, attached or standalone 8-way pixel VFX, HD 16:9 platformer worlds (parallax layers, autotile tilesets, 3D buildings), or the dynamic Bestiarium HTML gallery.
---

# Pixelsprite — Deterministic 3D-to-Pixel-Art Pipeline

Pure-Rust headless pipeline turning declarative JSON specs into deterministic, palette-indexed 2D pixel-art spritesheets (`Toon3Dither`, `Toon3`, `Toon5`), lossless WebP + Indexed PNG atlases, Oklab-dotized 8-way VFX with front/back depth split, HD 16:9 platformer world sets, and a zero-update dynamic Bestiarium viewer.

## Binary Resolution

1. Prefer `pixelsprite` on `PATH` if available.
2. Otherwise invoke the built release binary directly:
   ```text
   c:\Users\User\OneDrive\Desktop\project\pixelsprite\target\release\pixelsprite.exe
   ```
3. To rebuild the release binary (Windows requires stopping any running `serve` process first so `target/release/pixelsprite.exe` is unlocked):
   ```powershell
   Get-Process -Name pixelsprite -ErrorAction SilentlyContinue | Stop-Process -Force
   cargo build --release --manifest-path c:\Users\User\OneDrive\Desktop\project\pixelsprite\Cargo.toml
   ```
   Run `cargo clean --manifest-path ...` before rebuilding only when performing a clean rebuild. After rebuilding, restart the gallery server (`c:\Users\User\OneDrive\Desktop\project\pixelsprite\target\release\pixelsprite.exe serve output --port 8080`) if it was previously running.

> **Windows + OneDrive note:** On this workspace, `cargo`, `rustc`, `pixelsprite.exe`, and localhost probes typically require running outside the sandbox.

## CLI Quick Reference

| Subcommand | Usage & Exact Flags |
| --- | --- |
| `render` | `pixelsprite render <spec.json> --out <dir> [--preset <p>] [--sidescroller] [--weapon <w.json>] [--size 32\|64\|128] [--directions 1\|5\|8] [--outline tinted\|ink] [--shading toon3-dither\|toon3\|toon5] [--vary-seed] [--seed <N>]` |
| `batch` | `pixelsprite batch <input_dir> --out <dir> [--preset <p>] [--sidescroller] [--size 32\|64\|128] [--directions 1\|5\|8] [--outline tinted\|ink] [--shading toon3-dither\|toon3\|toon5] [--vary-seed] [--resume] [--jobs <N>]` |
| `watch` | `pixelsprite watch <spec.json> --out <dir> [--preset <p>] [--sidescroller] [--weapon <w.json>] [--size ...] [--directions ...] [--outline ...] [--shading ...] [--vary-seed] [--seed <N>] [--interval-ms 350]` |
| `vfx` | `pixelsprite vfx <spec.json> --out <dir> [--size 32\|64\|128\|256] [--directions 5\|8]` |
| `vfx-batch` | `pixelsprite vfx-batch <input_dir> --out <dir> [--size 32\|64\|128\|256] [--directions 5\|8]` |
| `vfx-preset` | `pixelsprite vfx-preset <preset> --out <dir> [--id <name>] [--size 32\|64\|128\|256] [--directions 5\|8] [--split <y>] [--palette "#h0,#h1,#h2,#h3"]` (`--id` defaults to `<preset>`) |
| `world` | `pixelsprite world <spec.json> --out <dir>` |
| `gallery` | `pixelsprite gallery --out <output/index.html>` |
| `serve` | `pixelsprite serve <output_dir> --port 8080` |
| `validate` | `pixelsprite validate <spec.json>` |
| `schema` | `pixelsprite schema [--example]` |

Built-in VFX presets for `vfx-preset` and `MonsterSpec.effects`: `slash_arc`, `flame_breath`, `ice_spikes`, `thunder_thrust`, `nature_bloom`, `earth_slam`, `poison_orb`, `arcane_ring`.

## Core Workflows

### 1. Monster / NPC / Boss + Attached VFX
1. Author a `MonsterSpec` JSON (see [references/monster-spec.md](./references/monster-spec.md)). Optionally attach `effects` entries that auto-bake into `<out>/vfx/<effect_id>/` during `render` or `batch`.
2. Validate before rendering:
   ```powershell
   pixelsprite validate examples/my_monster.json
   ```
3. Render one asset or a whole folder:
   ```powershell
   pixelsprite render examples/my_monster.json --out output/my_monster --size 128 --directions 5
   pixelsprite batch examples/dragons --out output/dragons --size 128 --resume
   ```
4. Inspect `<out>/validation.json` (`ok`, `clipped_frames`, `disconnected_frames`, `framing_warning`, `palette_colors`, `png_bytes`, `webp_bytes`) and visually inspect rendered sprites before signing off.

### 2. Standalone 8-Way VFX
- Quick preset (no JSON file needed):
  ```powershell
  pixelsprite vfx-preset ice_spikes --out output/vfx/ice_spikes --id ice_spikes --size 128 --directions 8 --split 0.55 --palette "#1c3370,#4085d6,#8cdbf7,#f5ffff"
  ```
- Custom layered effect: author a `VfxSpec` JSON (see [references/vfx-spec.md](./references/vfx-spec.md)), then run `pixelsprite vfx <spec.json> --out <dir>` or `pixelsprite vfx-batch <input_dir> --out <dir>`.
- Inspect `<out>/validation.json` (`empty_frames == 0`, `clipped_frames == 0`, `stray_dots`, `crumbs`) and visually inspect `<out>/review.png`.

### 3. HD 16:9 Platformer World Set
1. Author a `WorldSpec` JSON (see [references/world-spec.md](./references/world-spec.md)) with 4 seamless parallax layers (`640×360` default, exact 3× scale to 1080p), a 24-tile `32×32` (`256×96`) autotile sheet, and 3D buildings/props.
2. Render:
   ```powershell
   pixelsprite world examples/worlds/my_world.json --out output/worlds/my_world
   ```
3. Check `<out>/validation.json` and visually inspect `<out>/review.png`, `<out>/tileset/tileset.png`, and `<out>/preview.html`.

### 4. Dynamic Bestiarium Gallery
- Live HTTP mode (auto-discovers all monsters, standalone VFX, and worlds via `/api/assets` with no script updates):
  ```powershell
  pixelsprite serve output --port 8080
  ```
- Offline HTML bundle (uses `file://` directory picker fallback):
  ```powershell
  pixelsprite gallery --out output/index.html
  ```

## Critical Geometry, Alignment & QA Rules

- **Coordinate system:** Right-handed `+Y` up, `+Z` forward, `+X` character-left. Monsters and VFX share `camera_basis(yaw_deg, elevation_deg)`.
- **Joint overlap & connectivity:** Slightly overlap connected body parts so `disconnected_frames == 0`. Always verify `clipped_frames == 0` and `framing_warning == null` in `validation.json`.
- **Boss / dragon proportions:** Avoid chibi bat silhouettes by using `--size 128`, ~35–42 parts, ~1.8–2.1 units tall, explicit `pivot_override` on wing shoulders, and angled leading wing bones (~`rot Z = -116°`) rather than flat horizontal bars.
- **Attached VFX depth split & pivot alignment:**
  - Set `split` (`0.55` for ground slams/spikes, `0.85` for mid-body slashes/breaths) so `atlas_front.png` and `atlas_back.png` wrap cleanly around the character.
  - Set `RingWave.center` to the actual impact coordinates instead of `[0.0, 0.0, 0.0]` for forward-offset attacks.
  - Always align effect frame `pivot` to the monster frame `pivot` when compositing.
- **Visual sign-off:** Never declare visual quality from metrics alone — inspect `review.png` or rendered preview frames directly.

## Detailed Schema References

- Monsters, parts, materials, weapons & attached VFX: [references/monster-spec.md](./references/monster-spec.md)
- Standalone 8-way VFX layers & built-in presets: [references/vfx-spec.md](./references/vfx-spec.md)
- HD 16:9 platformer worlds, tilesets & 3D buildings: [references/world-spec.md](./references/world-spec.md)
