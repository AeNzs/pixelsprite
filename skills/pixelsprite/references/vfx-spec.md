# VfxSpec Reference (`schema_version: 1`)

Source of truth: `crates/pixelsprite-vfx/src/spec.rs` and `crates/pixelsprite-vfx/src/export.rs`.

## Top-Level `VfxSpec`

| Field | Type | Required | Default | Notes |
| --- | --- | --- | --- | --- |
| `schema_version` | `u32` | Yes | — | Must be `1`. |
| `id` | `string` | Yes | — | 1–64 characters. |
| `title` | `string` | No | `""` | Display label in `preview.html` / gallery. |
| `seed` | `u64` | No | `0` | Deterministic PRNG seed. |
| `place` | `VfxPlace` | No | `"caster"` | `caster`, `target`, or `projectile`. |
| `cell` | `u32` | Yes | — | One of `32`, `64`, `128`, `256`. |
| `frames` | `u32` | Yes | — | `1..=32`. |
| `fps` | `u32` | Yes | — | `>= 1`. |
| `loop_anim` | `bool` | No | `false` | True for looping orbs/auras. |
| `pitch_deg` | `f32` | No | `35.0` | Camera elevation angle. |
| `directions` | `DirectionSpec[]` | No | 8-way default | `{ name, yaw_deg }` list. |
| `dots_per_unit` | `f32` | No | `30.0` | Must be `>= 4.0`. |
| `center` | `[f32; 3]` | No | `[0, 0, 0]` | Camera/framing target offset. |
| `split` | `f32 \| null` | No | `null` | When set, writes `atlas_front.png` + `atlas_back.png`. |
| `outline` | `bool` | No | `true` | 1-dot Oklab sel-out outline. |
| `tone_threshold` | `f32` | No | `0.07` | Color banding sensitivity. |
| `coverage_cut` | `f32` | No | `0.48` | Median-sample occupancy threshold. |
| `supersample` | `u32` | No | `3` | `1..=4`. |
| `palette` | `[string; 4]` | Yes | — | 4 `#RRGGBB` hex colors (cool/dark to bright/hot). |
| `layers` | `VfxLayerSpec[]` | Yes | — | Must not be empty. |

## Built-In Presets

| Preset | Default `place` | Default `split` | Default `cell` | Best For |
| --- | --- | --- | --- | --- |
| `slash_arc` | `caster` | `0.85` | `128` | Sweeping melee slashes |
| `flame_breath` | `caster` | `0.85` | `128` | Directional fire cone / dragon breath |
| `ice_spikes` | `caster` | `0.55` | `128` | Erupting crystal spikes + frost decal |
| `thunder_thrust` | `caster` | `0.85` | `128` | Forward lightning beam + shock ring |
| `nature_bloom` | `caster` | `0.85` | `128` | Expanding leaf/pollen burst |
| `earth_slam` | `caster` | `0.55` | `128` | Ground fissure + rock spikes + shockwave |
| `poison_orb` | `projectile` | `null` | `64` | Looping projectile (`loop_anim: true`) |
| `arcane_ring` | `caster` | `0.85` | `128` | Dual rising/falling rune shockwaves |

## `VfxLayerSpec` Variants (tagged by `"kind"`)

1. **`slash_arc`**: `height`, `tilt_deg`, `radius`, `inner_radius`, `angle_start_deg`, `angle_end_deg`, `swing_time`, `life`, `noise_scale` (default `0.0`)
2. **`spikes_burst`**: `count`, `start_z`, `end_z`, `spread_x`, `max_height`, `run_time`, `hold_time`
3. **`clump_volume`**: `count`, `origin` (`[f32; 3]`), `direction` (`[f32; 3]`), `speed`, `spread`, `radius`, `life` (default `0.0`)
4. **`beam_bolt`**: `start` (`[f32; 3]`), `length`, `width`, `segments`, `branches`, `life`
5. **`ring_wave`**: `center` (`[f32; 3]`, default `[0,0,0]`), `height`, `start_radius`, `end_radius`, `thickness`, `rise_height`, `life`
6. **`ground_decal`**: `start_z`, `length`, `width`, `run_time`, `hold_time`
7. **`bits_emitter`**: `count`, `origin` (`[f32; 3]`), `velocity` (`[f32; 3]`), `spread`, `gravity`, `size`, `length`, `life`, `spawn_window` (default `0.0`)

## Output Bundle Layout

- `atlas.png` — Indexed PNG spritesheet (`frames × directions`).
- `atlas_front.png`, `atlas_back.png` — Present when `split` is set.
- `review.png` — 4-direction dark + light contact sheet.
- `metadata.json` — Frame rects, pivots, FPS, `split`/`split_y`, Bestiarium metadata.
- `validation.json` — `ok`, `frame_count`, `palette_colors`, `stray_dots`, `crumbs`, `clipped_frames`, `empty_frames`, `png_bytes`, `duration_ms`, `errors`.
- `preview.html` — Standalone interactive preview.
- `spec.json` — Serialized effective `VfxSpec`.

## Custom `VfxSpec` Example

```json
{
  "schema_version": 1,
  "id": "frost_slam",
  "title": "Frost Slam",
  "seed": 108,
  "place": "caster",
  "cell": 128,
  "frames": 8,
  "fps": 16,
  "loop_anim": false,
  "pitch_deg": 28.0,
  "dots_per_unit": 30.0,
  "center": [0.0, 0.45, 0.65],
  "split": 0.55,
  "outline": true,
  "tone_threshold": 0.06,
  "coverage_cut": 0.46,
  "supersample": 3,
  "palette": ["#1c3370", "#4085d6", "#8cdbf7", "#f5ffff"],
  "layers": [
    {
      "kind": "ground_decal",
      "start_z": 0.25,
      "length": 1.45,
      "width": 0.52,
      "run_time": 0.16,
      "hold_time": 0.44
    },
    {
      "kind": "ring_wave",
      "center": [0.0, 0.0, 0.85],
      "height": 0.08,
      "start_radius": 0.24,
      "end_radius": 0.96,
      "thickness": 0.26,
      "rise_height": 0.14,
      "life": 0.54
    },
    {
      "kind": "spikes_burst",
      "count": 7,
      "start_z": 0.52,
      "end_z": 1.42,
      "spread_x": 0.44,
      "max_height": 0.92,
      "run_time": 0.16,
      "hold_time": 0.46
    },
    {
      "kind": "bits_emitter",
      "count": 14,
      "origin": [0.0, 0.30, 0.85],
      "velocity": [0.0, 2.0, 0.7],
      "spread": 1.4,
      "gravity": 8.0,
      "size": 0.06,
      "length": 0.12,
      "life": 0.34,
      "spawn_window": 0.12
    }
  ]
}
```
