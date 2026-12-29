# MonsterSpec Reference (`schema_version: 1`)

Source of truth: `crates/pixelsprite-core/src/spec.rs`. Run `pixelsprite schema --example` to print the full live JSON Schema from the binary.

## Top-Level `MonsterSpec`

| Field | Type | Required | Notes |
| --- | --- | --- | --- |
| `schema_version` | `u32` | Yes | Must be `1`. |
| `id` | `string` | Yes | 1–64 ASCII `[a-zA-Z0-9_-]`; not a Windows reserved device name. |
| `archetype` | `Archetype` | Yes | See enum table below. |
| `seed` | `u64` | No | Default `0`. Used for deterministic variation with `--vary-seed`. |
| `palette_groups` | `map<string, "#RRGGBB">` | Yes | Must not be empty. Material names mapped to hex colors. |
| `material_finishes` | `map<string, MaterialFinish>` | No | Default `{}`. Optional finish per material group. |
| `parts` | `PartSpec[]` | Yes | Must not be empty. |
| `effects` | `MonsterEffectRef[]` | No | Default `[]`. Auto-baked to `<out>/vfx/<id>/` on `render`/`batch`. |

## `PartSpec`

| Field | Type | Required | Default | Notes |
| --- | --- | --- | --- | --- |
| `id` | `string` | Yes | — | Unique across `parts`. |
| `shape` | `ShapeKind` | Yes | — | Geometric primitive. |
| `bone` | `BoneTag` | Yes | — | Rig attachment bone. |
| `pos` | `[f32; 3]` | Yes | — | `[x, y, z]` (`+Y` up, `+Z` forward, `+X` character-left). |
| `rot` | `[f32; 3]` | No | `[0, 0, 0]` | Euler rotation in degrees. |
| `size` | `[f32; 3]` | Yes | — | Width, height, depth. |
| `mat` | `string` | Yes | — | Key in `palette_groups`. |
| `mirror_x` | `bool` | No | `false` | Mirrors across X axis (keep `pos[0] > 0`). |
| `outline` | `OutlineMode` | No | `"full"` | `full`, `silhouette_only`, or `none`. |
| `pivot_override` | `[f32; 3] \| null` | No | `null` | Explicit joint pivot (use on wing shoulders). |
| `emissive` | `bool` | No | `false` | Unshaded glowing surface (eyes, runes, cores). |
| `taper` | `[f32; 2]` | No | `[1.0, 1.0]` | `[x_taper, z_taper]` toward top of part. |
| `bend` | `f32` | No | `0.0` | Curvature deformation along part length. |

## `MonsterEffectRef`

| Field | Type | Required | Notes |
| --- | --- | --- | --- |
| `id` | `string` | Yes | Output folder name under `<out>/vfx/<id>/`. |
| `trigger` | `AnimationKind` | Yes | Animation that triggers this VFX. |
| `preset` | `string` | Yes | One of the 8 built-in VFX presets (`slash_arc`, `flame_breath`, `ice_spikes`, `thunder_thrust`, `nature_bloom`, `earth_slam`, `poison_orb`, `arcane_ring`). |
| `palette` | `[string; 4] \| null` | No | 4-color `#RRGGBB` ramp (darkest to hottest); defaults to the chosen preset's palette. |
| `split` | `f32 \| null` | No | Depth-split height; emits `atlas_front.png` + `atlas_back.png`. Defaults to the preset's `split`. |
| `cell` | `u32 \| null` | No | Overrides the VFX preset `cell`; defaults to the render preset `sprite_size` (see `--size`). |
| `frames` | `u32 \| null` | No | Defaults to `8`. |
| `fps` | `u32 \| null` | No | Defaults to `16`. |
| `scale` | `f32 \| null` | No | Multiplies VFX `dots_per_unit` (see [vfx-spec.md](./vfx-spec.md)). |
| `seed` | `u64 \| null` | No | Deterministic VFX seed override; defaults to the preset's seed. |
| `outline` | `bool \| null` | No | Defaults to `true`. |

## `WeaponAttachmentSpec` (`--weapon <path>`)

| Field | Type | Required | Notes |
| --- | --- | --- | --- |
| `schema_version` | `u32` | Yes | Must be `1`. |
| `id` | `string` | Yes | Asset id. |
| `palette_groups` | `map<string, "#RRGGBB">` | Yes | Merged onto monster materials. |
| `material_finishes` | `map<string, MaterialFinish>` | No | Default `{}`. |
| `parts` | `PartSpec[]` | Yes | Merged onto the `weapon` bone. |

## Exact Enums

- **`Archetype`**: `biped`, `quadruped`, `flying`, `blob`
- **`ShapeKind`**: `sphere`, `ellipsoid`, `box`, `rounded_box`, `cylinder`, `capsule`, `cone`, `torus`, `prism`
- **`BoneTag`**: `root`, `torso`, `head`, `arm_l`, `arm_r`, `leg_l`, `leg_r`, `wing_l`, `wing_r`, `tail`, `eye`, `horn`, `weapon`
- **`OutlineMode`**: `full`, `silhouette_only`, `none`
- **`MaterialFinish`**: `matte`, `metal`, `glossy`
- **`AnimationKind`**: `idle`, `walk`, `attack`, `hit`, `death`, `special`, `jump`, `fall`, `dodge_roll`, `ground_slam`, `ledge_grab`

## Minimal Valid Example

```json
{
  "schema_version": 1,
  "id": "ember_imp",
  "archetype": "biped",
  "seed": 42,
  "palette_groups": {
    "skin": "#8a3b4f",
    "horn": "#e5d5b5",
    "eye": "#ffe066",
    "blade": "#8e99ad"
  },
  "material_finishes": {
    "blade": "metal",
    "eye": "glossy"
  },
  "parts": [
    {
      "id": "body",
      "shape": "ellipsoid",
      "bone": "torso",
      "pos": [0.0, 0.55, 0.0],
      "rot": [0.0, 0.0, 0.0],
      "size": [0.46, 0.50, 0.34],
      "mat": "skin",
      "mirror_x": false,
      "outline": "full",
      "pivot_override": null,
      "emissive": false,
      "taper": [0.85, 0.90],
      "bend": 0.0
    },
    {
      "id": "head",
      "shape": "sphere",
      "bone": "head",
      "pos": [0.0, 0.96, 0.02],
      "rot": [0.0, 0.0, 0.0],
      "size": [0.40, 0.36, 0.36],
      "mat": "skin"
    },
    {
      "id": "eye",
      "shape": "sphere",
      "bone": "eye",
      "pos": [0.10, 1.00, 0.18],
      "size": [0.08, 0.09, 0.06],
      "mat": "eye",
      "mirror_x": true,
      "outline": "none",
      "emissive": true
    },
    {
      "id": "horn",
      "shape": "cone",
      "bone": "horn",
      "pos": [0.13, 1.22, 0.0],
      "rot": [0.0, 0.0, -24.0],
      "size": [0.10, 0.22, 0.10],
      "mat": "horn",
      "mirror_x": true,
      "taper": [0.4, 0.4],
      "bend": 0.15
    },
    {
      "id": "leg",
      "shape": "capsule",
      "bone": "leg_l",
      "pos": [0.14, 0.19, 0.0],
      "size": [0.15, 0.36, 0.15],
      "mat": "skin",
      "mirror_x": true
    },
    {
      "id": "dagger",
      "shape": "box",
      "bone": "weapon",
      "pos": [0.34, 0.52, 0.22],
      "rot": [25.0, 0.0, 0.0],
      "size": [0.06, 0.34, 0.10],
      "mat": "blade",
      "taper": [0.3, 0.5]
    }
  ],
  "effects": [
    {
      "id": "ember_breath",
      "trigger": "special",
      "preset": "flame_breath",
      "palette": ["#3b0e16", "#d93218", "#ff911a", "#fff5a8"],
      "split": 0.85,
      "cell": 64,
      "frames": 8,
      "fps": 16,
      "outline": true
    }
  ]
}
```
