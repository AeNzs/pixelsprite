# WorldSpec Reference (`schema_version: 1`)

Source of truth: `crates/pixelsprite-world/src/spec.rs` and `crates/pixelsprite-world/src/export.rs`.

## Top-Level `WorldSpec`

| Field | Type | Required | Default | Notes |
| --- | --- | --- | --- | --- |
| `schema_version` | `u32` | Yes | — | Must be `1`. |
| `id` | `string` | Yes | — | 1–64 characters. |
| `title` | `string` | No | `""` | Display label in `preview.html` / gallery. |
| `seed` | `u64` | No | `0` | Deterministic world generation seed. |
| `parallax` | `ParallaxSpec` | Yes | — | 4 horizontally seamless parallax layers. |
| `tileset` | `TilesetSpec` | Yes | — | 24-tile (`8×3`) autotile platformer sheet. |
| `buildings` | `BuildingSpec[]` | Yes | — | Must not be empty; unique `id`s (case-insensitive). |
| `scene_layout` | `ScenePlacement[]` | No | `[]` | Placement of buildings in `review.png` / `preview.html`. |

## `ParallaxSpec`

| Field | Type | Required | Default | Notes |
| --- | --- | --- | --- | --- |
| `width` | `u32` | No | `640` | `>= 64`. `640×360` is HD 16:9 (exact 3× scale to 1080p). |
| `height` | `u32` | No | `360` | `>= 64`. |
| `sky_ramp` | `[string; 4]` | Yes | — | 4 `#RRGGBB` sky gradient stops. |
| `far_color` | `string` | Yes | — | `#RRGGBB` distant silhouette layer. |
| `mid_color` | `string` | Yes | — | `#RRGGBB` mid silhouette layer. |
| `near_color` | `string` | Yes | — | `#RRGGBB` near silhouette layer. |
| `ember_color` | `string` | Yes | — | `#RRGGBB` fire/ember highlight color. |
| `moon_color` | `string` | Yes | — | `#RRGGBB` moon/sky light source color. |

## `TilesetSpec`

| Field | Type | Required | Default | Notes |
| --- | --- | --- | --- | --- |
| `tile_size` | `u32` | No | `32` | `16`, `32`, or `64` (`32` gives a `256×96` 8×3 sheet). |
| `top_ramp` | `[string; 3]` | Yes | — | 3 `#RRGGBB` top-surface colors. |
| `stone_ramp` | `[string; 3]` | Yes | — | 3 `#RRGGBB` masonry/cobblestone colors. |
| `wood_ramp` | `[string; 3]` | Yes | — | 3 `#RRGGBB` timber/bridge/ladder colors. |
| `emissive_color` | `string` | Yes | — | `#RRGGBB` magma/ember crack accent. |
| `summon_color` | `string` | Yes | — | `#RRGGBB` rune/summon floor accent. |

## `BuildingSpec`

| Field | Type | Required | Default | Notes |
| --- | --- | --- | --- | --- |
| `id` | `string` | Yes | — | Unique across `buildings`. |
| `title` | `string` | No | `""` | Display label. |
| `size` | `u32` | No | `128` | `32`, `64`, `128`, or `256`. |
| `frames` | `u32` | No | `1` | `1..=8`. |
| `elevation_deg` | `f32` | No | `0.0` | Camera pitch. |
| `yaw_deg` | `f32` | No | `0.0` | Camera yaw. |
| `anim_style` | `BuildingAnimStyle` | No | `"static"` | `static`, `ember_flicker`, `summon_pulse`, or `banner_sway`. |
| `palette_groups` | `map<string, "#RRGGBB">` | Yes | — | Material color map. |
| `material_finishes` | `map<string, MaterialFinish>` | No | `{}` | Optional `matte`, `metal`, `glossy`. |
| `parts` | `PartSpec[]` | Yes | — | Reuses `pixelsprite-core` `PartSpec` (see [monster-spec.md](./monster-spec.md)). |
| `platform_tops` | `[f32; 3][]` | No | `[]` | Walkable ledge metadata `[x0, x1, y]`. |
| `door_rect` | `[f32; 4] \| null` | No | `null` | Optional doorway rect `[x, y, w, h]`. |

## `ScenePlacement`

- `building_id` (`string`, required): must match a `BuildingSpec.id`.
- `x_px` (`i32`, required): horizontal pixel offset in the `review.png` / `preview.html` strip.
- `y_offset_px` (`i32`, optional, default `0`): vertical offset relative to `ground_top_y`.

## Output Bundle Layout

- `parallax/layer_0_sky.png` .. `parallax/layer_3_near.png` — 4 seamless RGBA PNG layers.
- `tileset/tileset.png` — `8×3` (24-tile) autotile sheet (`256×96` at `tile_size: 32`).
- `tileset/tileset.json` — Tile grid metadata (`tile_size`, `columns: 8`, `rows: 3`, `tiles`).
- `buildings/<id>/atlas.png` + `buildings/<id>/metadata.json` — 3D building spritesheet, `ground_y`, `platform_tops`, `door_rect`.
- `review.png` — Full composite 16:9 snapshot.
- `preview.html` — Interactive 16:9 scrolling parallax preview with layer toggles and speed slider.
- `metadata.json` — Bestiarium manifest (`kind: "world"`, `aspect: "16:9"`).
- `validation.json` — `ok`, `width`, `height`, `parallax_layers`, `tile_count`, `building_count`, `duration_ms`, `errors`.
- `spec.json` — Serialized effective `WorldSpec`.

## Compact Valid Example

```json
{
  "schema_version": 1,
  "id": "ash_outpost",
  "title": "Ash Outpost",
  "seed": 7,
  "parallax": {
    "width": 640,
    "height": 360,
    "sky_ramp": ["#140c1c", "#2e1730", "#612a36", "#a84c3a"],
    "far_color": "#261a2e",
    "mid_color": "#1d1526",
    "near_color": "#130f1c",
    "ember_color": "#ff8833",
    "moon_color": "#ffe8c2"
  },
  "tileset": {
    "tile_size": 32,
    "top_ramp": ["#4f4a5c", "#3b3747", "#2a2633"],
    "stone_ramp": ["#5b5566", "#423d4d", "#2c2836"],
    "wood_ramp": ["#6e4933", "#523525", "#382419"],
    "emissive_color": "#ff6a2b",
    "summon_color": "#b266ff"
  },
  "buildings": [
    {
      "id": "summon_shrine",
      "title": "Summon Shrine",
      "size": 128,
      "frames": 4,
      "elevation_deg": 10.0,
      "yaw_deg": 0.0,
      "anim_style": "summon_pulse",
      "palette_groups": {
        "stone": "#4d4757",
        "rune": "#c077ff"
      },
      "parts": [
        {
          "id": "plinth",
          "shape": "box",
          "bone": "root",
          "pos": [0.0, 0.25, 0.0],
          "size": [1.4, 0.5, 0.8],
          "mat": "stone"
        },
        {
          "id": "ring",
          "shape": "torus",
          "bone": "root",
          "pos": [0.0, 0.95, 0.0],
          "rot": [90.0, 0.0, 0.0],
          "size": [0.9, 0.14, 0.9],
          "mat": "rune",
          "emissive": true
        }
      ],
      "platform_tops": [[-0.7, 0.7, 0.5]],
      "door_rect": null
    }
  ],
  "scene_layout": [
    { "building_id": "summon_shrine", "x_px": 256, "y_offset_px": 0 }
  ]
}
```
