# pixelsprite

Pure-Rust, deterministic, headless 3D-to-pixel-art generator for monster/NPC spritesheets, 8-way procedural VFX, and HD 16:9 platformer world sets.

Given a compact JSON blueprint (`MonsterSpec`), `pixelsprite` builds procedural 3D geometry (with optional `taper` and `bend` deformations and UV-seam normal welding), auto-rigs by bone tags across 4 body archetypes (`biped`, `quadruped`, `flying`, `blob`), rasterizes 2-pass orthographic frames (`25°` default elevation or `8°` side-scroller preset, `2×` supersampling with majority coverage) with locked global framing, applies camera-locked **Toon 3-color + Bayer 2×2 ordered dithering** (configurable `toon3-dither` / `toon3` / `toon5`), screen-space crease AO, per-material finishes (`matte` / `metal` / `glossy`), `emissive` protection, selective 1px outlines, anchored ground contact shadows, and a global `<= 64`-color palette, then atomically exports **8-bit Indexed PNG (`PLTE`+`tRNS`)** + lossless WebP spritesheets, metadata, validation reports (including silhouette connectivity checks), attached split-depth VFX, `preview.html`, and an interactive **Bestiarium** gallery.

## Install

```bash
# Run via npm (after publishing) or directly from a tagged GitHub Release
npx pixelsprite --help
npx github:AeNzs/pixelsprite --help

# Or install from source with Cargo
cargo install --git https://github.com/AeNzs/pixelsprite pixelsprite-cli

# Install the reusable agent skill
npx skills add AeNzs/pixelsprite@pixelsprite -g -y
```

## Build

```powershell
cargo build --release
```

Binary output: `target/release/pixelsprite.exe`

## CLI Usage

### Render & Watch Characters

```powershell
# Default 64x64, 5 directions, 6 animations (105 frames), toon3-dither shading, 2x SSAA
.\target\release\pixelsprite.exe render examples\monsters\imp_biped.json --out output\imp_biped

# Side-scroller preset (1 side direction, 11 animations) with weapon attachment
.\target\release\pixelsprite.exe render examples\monsters\imp_biped.json --sidescroller --weapon examples\weapons\iron_greatsword.json --out output\imp_greatsword

# Custom size (32|64|128), 8 directions, shading mode, single dark ink outline, deterministic seed shift
.\target\release\pixelsprite.exe render examples\monsters\wolf_quadruped.json --out output\wolf_8dir --size 128 --directions 8 --shading toon3 --outline ink --seed 777 --vary-seed

# Live re-render on blueprint, preset, or weapon file save
.\target\release\pixelsprite.exe watch examples\monsters\imp_biped.json --sidescroller --weapon examples\weapons\iron_greatsword.json --out output\watch_imp
```

### Batch Render, Universal Gallery & Local Server

```powershell
# Render the 4 example monsters, 10 medieval NPCs, or 5 boss dragons (with attached split VFX)
.\target\release\pixelsprite.exe batch examples\monsters --out output\gallery
.\target\release\pixelsprite.exe batch examples\npc_medieval --out output\npc_medieval
.\target\release\pixelsprite.exe batch examples\dragons --out output\dragons --size 128

# Resume an existing batch (verifies effective_hash, pipeline_rev, validation, payload BLAKE3, and attached VFX)
.\target\release\pixelsprite.exe batch examples\dragons --out output\dragons --size 128 --resume

# Write the universal zero-update dynamic Bestiarium HTML gallery (file:// directory picker fallback)
.\target\release\pixelsprite.exe gallery --out output\index.html

# Serve any output directory over local HTTP (auto-discovers monsters, VFX, and worlds at /api/assets)
.\target\release\pixelsprite.exe serve output --port 8080
```

### 8-Way Procedural VFX & HD 16:9 Platformer Worlds

```powershell
# Standalone 8-way VFX from JSON spec, directory batch, or built-in preset
.\target\release\pixelsprite.exe vfx examples\vfx\ice_spikes.json --out output\vfx\ice_spikes
.\target\release\pixelsprite.exe vfx-batch examples\vfx --out output\vfx
.\target\release\pixelsprite.exe vfx-preset slash_arc --out output\vfx\slash --id slash --size 128 --directions 8 --split 0.85

# HD 16:9 platformer world set (4 seamless parallax layers, 24-tile 32x32 tileset, 3D animated buildings)
.\target\release\pixelsprite.exe world examples\worlds\ruined_medieval_town.json --out output\worlds\ruined_medieval_town
```

### Validate & Schema Export

```powershell
# Validate a blueprint JSON without rendering
.\target\release\pixelsprite.exe validate examples\monsters\bat_flying.json

# Print MonsterSpec JSON Schema (or include a compact example)
.\target\release\pixelsprite.exe schema
.\target\release\pixelsprite.exe schema --example
```

## Blueprint Features (`MonsterSpec` & `WeaponAttachmentSpec`)

- **9 procedural primitives:** `sphere`, `ellipsoid`, `box`, `rounded_box`, `cylinder`, `capsule`, `cone`, `torus`, `prism`.
- **Deformations (optional per part):** `taper: [bottom_xz, top_xz]` (`0.05..=3.0`) and `bend: deg` (`-180..=180`, applied in physical scaled space so slender horns/tails curve proportionally to their length).
- **Material finishes (optional `material_finishes` map):** `matte` (default), `metal`, or `glossy`.
- **Emissive & outline control:** `emissive: true` skips darkening/AO and pins colors during palette quantization; `outline`: `full`, `silhouette_only`, or `none`.
- **11 animations with `--sidescroller`:** default 6 (`idle`, `walk`, `attack`, `hit`, `death`, `special`) plus 5 side-scroller poses (`jump`, `fall`, `dodge_roll`, `ground_slam`, `ledge_grab`).
- **Weapon attachments (`--weapon`):** validates `WeaponAttachmentSpec` (all parts on `BoneTag::Weapon`) and deterministically replaces existing weapon parts with `wpn__` namespacing.
- **Attached VFX (`effects`):** references any of the 8 built-in VFX presets (`slash_arc`, `flame_breath`, `ice_spikes`, `thunder_thrust`, `nature_bloom`, `earth_slam`, `poison_orb`, `arcane_ring`) and auto-bakes `<out>/vfx/<id>/` with optional front/back depth split.
- **Safe mirroring:** `mirror_x: true` duplicates across `X` with winding preserved and rejects `pos.x == 0` self-mirroring.

## Workspace Structure

- `crates/pixelsprite-core`: Schema (`MonsterSpec`, `WeaponAttachmentSpec`, `MonsterEffectRef`), `RenderPreset` (including `RenderPreset::sidescroller()`), validation, deterministic `blake3` hashing (`PIPELINE_REV = 5`)
- `crates/pixelsprite-mesh`: 9 procedural 3D primitives, physical-space `taper`/`bend`, UV-seam normal welding, and winding-safe `mirror_x`
- `crates/pixelsprite-rig`: Auto-rigging for 4 archetypes (`biped`, `quadruped`, `flying`, `blob`), inner shoulder & weapon-grip pivots, shared quadruped limb pivots, and stateless 11-animation evaluator
- `crates/pixelsprite-render`: 2-pass orthographic CPU rasterizer with locked global framing, `2×` supersampling (majority coverage + detail preservation), and grounded shadow anchors
- `crates/pixelsprite-pixel`: Camera-locked `toon3-dither` (default) / `toon3` / `toon5`, crease AO, selective 1px outline, pinned emissive + shadow colors, and deterministic global palette (`<= 64`)
- `crates/pixelsprite-export`: Fixed-cell atlas packer with multi-page pagination, atomic **8-bit Indexed PNG** + lossless WebP export, parity & 8-connected silhouette validator, and self-contained `preview.html`
- `crates/pixelsprite-vfx`: Pure-Rust 8-way procedural VFX engine (Oklab dotizing, sel-out outlines, 7 composable layers, 8 built-in presets, front/back depth split)
- `crates/pixelsprite-world`: Pure-Rust HD 16:9 platformer world generator (4 seamless parallax layers, 24-tile `32×32` autotile sheet, 3D animated buildings, scrolling `preview.html`)
- `crates/pixelsprite-cli`: `render`, `batch`, `watch`, `vfx`, `vfx-batch`, `vfx-preset`, `world`, `gallery`, `serve` (live `/api/assets` scanner), `validate`, and `schema`
- `examples/`: `monsters/` (4), `npc_medieval/` (10), `dragons/` (5 boss dragons with attached VFX), `vfx/` (5 standalone VFX), `weapons/` (`iron_greatsword`), and `worlds/` (`ruined_medieval_town`)
- `skills/pixelsprite/`: Portable Antigravity agent skill (`SKILL.md` + `references/`)
- `docs/`: Design specification, implementation plan, and initial draft

## Output Structure

Each rendered character directory (`<out>/` for `render`, `<out>/<asset_id>/` for `batch`) contains:

| File | Description |
|---|---|
| `config.json` | Effective `MonsterSpec` and `RenderPreset` used for the render |
| `atlas.png` / `atlas_{page}.png` | Fixed-cell **8-bit Indexed PNG (`PLTE`+`tRNS`)** spritesheet(s) with binary alpha |
| `atlas.webp` / `atlas_{page}.webp` | Lossless WebP spritesheet(s) verified pixel-identical to PNG |
| `metadata.json` | Engine-neutral frame rects, ground pivots, directions, animations, hashes, `pipeline_rev`, and payload BLAKE3 manifest |
| `palette.png` | Global Indexed PNG palette swatch strip (`<= 63` opaque colors + transparent index `0`) |
| `validation.json` | Frame count, palette count, PNG/WebP parity, clipping, `disconnected_frames`, framing warnings, and core render timing |
| `preview.html` | Self-contained nearest-neighbor (`1x`–`8x`) previewer (embeds smallest atlas format; timing-free) |
| `effects.json` & `vfx/<id>/` | Present when `effects` are attached (`atlas.png`, optional `atlas_front.png`/`atlas_back.png`, `review.png`, `metadata.json`, `validation.json`, `preview.html`) |

Batch runs additionally write `batch_report.json` and the interactive Bestiarium `index.html` at `<out>/` (embedding the smaller of PNG/WebP for batches of `<= 40` assets). Batch preflight rejects case-insensitive duplicate `id`s (Windows-safe) before writing any output, and failed bundle validations never overwrite an existing valid output directory.

## Determinism & Cache Guarantees

- **Same-environment determinism:** On the same OS, CPU, and binary build, `atlas*.png`, `atlas*.webp`, `palette.png`, `config.json`, `metadata.json`, and `preview.html` are bit-for-bit deterministic.
- **Timing separation:** Execution timings live in `validation.json` (`duration_ms` before export/encoding) and `batch_report.json` (end-to-end wall-clock per entry and batch).
- **Cache invalidation & integrity (`--resume`):** `effective_hash` incorporates `MonsterSpec`, `RenderPreset`, `generator_version`, and `pipeline_rev` (currently `5`). `--resume` only skips an asset if `effective_hash`, `pipeline_rev`, `validation.json` (`ok: true`), the size + BLAKE3 checksum of every required payload file, and attached `effects.json`/`vfx/<id>/` files match on disk.

## Measured Release Benchmarks

Illustrative local Windows measurements (`rustc 1.98.1`, `--release`, default preset: `64×64`, `25°` elevation, `2×` SSAA, `toon3-dither`, 5 directions, 6 animations = 105 frames per asset, crease AO + ground shadow):

### 4 Example Monsters (`examples/monsters/`, batch: `138 ms`, `index.html`: `280,505 B`)

| Monster | Archetype | Palette | `atlas.png` (Indexed) | `atlas.webp` (lossless) | Clipped | Disconnected |
|---|---|---:|---:|---:|---:|---:|
| `bat_flying` | `flying` | 27 | **47,087 B** | 109,912 B | 0 | 0 |
| `imp_biped` | `biped` | 33 | **41,584 B** | 107,572 B | 0 | 0 |
| `slime_blob` | `blob` | 18 | **30,064 B** | 80,036 B | 0 | 0 |
| `wolf_quadruped` | `quadruped` | 21 | **38,573 B** | 92,906 B | 0 | 0 |

### 10 Medieval Town NPCs (`examples/npc_medieval/`, 1,050 frames, batch: `216 ms`, `index.html`: `674,086 B`)

- **Status:** `10/10` succeeded, `0` failed, `0` clipped frames, `0` disconnected frames, `0` framing warnings
- **Palette range:** `23–37` colors per NPC
- **Indexed PNG range:** `29,656 – 46,202 B` per 105-frame spritesheet
- **Lossless WebP range:** `83,366 – 127,166 B` per 105-frame spritesheet
