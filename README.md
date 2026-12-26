# pixelsprite

Pure-Rust, deterministic, headless 3D-to-pixel-art monster & NPC spritesheet generator.

Given a compact JSON blueprint (`MonsterSpec`), `pixelsprite` builds procedural 3D geometry, auto-rigs by bone tags across 4 body archetypes (`biped`, `quadruped`, `flying`, `blob`), rasterizes 2-pass orthographic frames (`25°` default elevation) with locked global framing, applies camera-locked **5-tier quantized toon shading** with Blinn-Phong specular highlights, `emissive` support, selective 1px outlines, solid ground contact shadows, and a global `<= 64`-color palette, then atomically exports lossless WebP + PNG spritesheets, metadata, validation reports, `preview.html`, and an interactive **Bestiarium** gallery (`index.html`) with synchronized canvas animations and embedded WebP data URIs (works on `file://` and embedded previews).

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

### Batch Render with Resume & Bestiarium Gallery

```powershell
# Render the 4 example monsters
.\target\release\pixelsprite.exe batch examples\monsters --out output\gallery

# Render the 10 medieval fantasy town NPCs
.\target\release\pixelsprite.exe batch examples\npc_medieval --out output\npc_medieval

# Resume an existing batch (skips valid outputs matching effective_hash)
.\target\release\pixelsprite.exe batch examples\monsters --out output\gallery --resume
```

### Validate & Schema Export

```powershell
# Validate a blueprint JSON without rendering
.\target\release\pixelsprite.exe validate examples\monsters\bat_flying.json

# Print MonsterSpec JSON Schema (or include a compact example)
.\target\release\pixelsprite.exe schema
.\target\release\pixelsprite.exe schema --example
```

## Workspace Structure

- `crates/pixelsprite-core`: Schema `MonsterSpec`, `RenderPreset`, validation, deterministic `blake3` hashing
- `crates/pixelsprite-mesh`: 9 procedural 3D primitives with winding-safe `mirror_x` expansion
- `crates/pixelsprite-rig`: Auto-rigging for 4 archetypes (`biped`, `quadruped`, `flying`, `blob`) & stateless 6-animation evaluator
- `crates/pixelsprite-render`: 2-pass orthographic CPU rasterizer with locked global framing and `GBuffer` (including `emissive`)
- `crates/pixelsprite-pixel`: Camera-locked 5-tier toon shading, specular, selective 1px outline, ground contact shadow, and deterministic global palette (`<= 64`)
- `crates/pixelsprite-export`: Fixed-cell atlas packer with multi-page pagination, atomic PNG/lossless-WebP export, parity validator, and `preview.html`
- `crates/pixelsprite-cli`: `render`, `batch` (`rayon`, Ctrl+C, `--resume`, Bestiarium `index.html`), `validate`, and `schema`
- `examples/monsters/`: 4 example monsters (`imp_biped`, `wolf_quadruped`, `bat_flying`, `slime_blob`)
- `examples/npc_medieval/`: 10 medieval fantasy town NPCs (`town_guard`, `blacksmith`, `innkeeper`, `alchemist`, `baker`, `merchant`, `bard`, `elder_mage`, `herbalist`, `shop_cat`)
- `docs/`: Design specification, implementation plan, and initial draft

## Output Structure

Each rendered directory (`<out>/` for `render`, `<out>/<asset_id>/` for `batch`) contains:

| File | Description |
|---|---|
| `config.json` | Effective `MonsterSpec` and `RenderPreset` used for the render |
| `atlas.png` / `atlas_{page}.png` | Fixed-cell RGBA spritesheet(s) with binary alpha |
| `atlas.webp` / `atlas_{page}.webp` | Lossless WebP spritesheet(s) verified pixel-identical to PNG |
| `metadata.json` | Engine-neutral frame rects, ground pivots, directions, animations, and hashes |
| `palette.png` | Global palette swatch strip (`<= 63` opaque colors + transparent index `0`) |
| `validation.json` | Frame count, palette count, PNG/WebP parity, clipping, framing ratio, and timing |
| `preview.html` | Self-contained nearest-neighbor (`1x`–`8x`) sprite previewer (default `front_diag`, background switcher) |

Batch runs additionally write `batch_report.json` and the interactive Bestiarium `index.html` at `<out>/` (with embedded WebP data URIs for batches of `<= 40` assets).

## Measured Release Benchmarks

Measured locally on Windows (`rustc 1.98.1`, `--release`, default preset: `64x64`, `25°` elevation, 5 directions, 6 animations = 105 frames per asset, 5-tier shading + emissive + ground shadow):

### 4 Example Monsters (`examples/monsters/`, batch: `86–98 ms`)

| Monster | Archetype | Frames | Time (ms) | `atlas.png` (bytes) | `atlas.webp` (bytes) | Palette Colors | `idle_height_ratio` |
|---|---|---:|---:|---:|---:|---:|---:|
| `bat_flying` | `flying` | 105 | 52 | 188,153 | 115,484 | 40 | 0.790 |
| `imp_biped` | `biped` | 105 | 39 | 190,323 | 120,348 | 48 | 0.758 |
| `wolf_quadruped` | `quadruped` | 105 | 51 | 190,034 | 105,170 | 30 | 0.734 |
| `slime_blob` | `blob` | 105 | 36 | 151,433 | 93,648 | 26 | 0.576 |

### 10 Medieval Town NPCs (`examples/npc_medieval/`, 1,050 frames total)

- **Total wall-clock time:** `115–126 ms` (`10/10` succeeded, `0` failed, `0` framing warnings)
- **Palette range:** `33–55` colors per NPC
- **Embedded Bestiarium `index.html`:** `~1.74 MB` (all 10 animated WebP atlases inlined)
