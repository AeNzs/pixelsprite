# pixelsprite MVP Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Membangun pipeline generator aset monster pixel art 2D dari blueprint 3D JSON secara lokal dan deterministik dalam pure-Rust (CPU software rasterizer) yang menghasilkan spritesheet WebP lossless, PNG, palet ≤64 warna, metadata JSON, laporan validasi, dan `preview.html`, lengkap dengan batch runner paralel.

**Architecture:** Cargo workspace dengan 7 crate berbasis domain (`pixelsprite-core`, `pixelsprite-mesh`, `pixelsprite-rig`, `pixelsprite-render`, `pixelsprite-pixel`, `pixelsprite-export`, `pixelsprite-cli`). Blueprint monster hemat-token (`MonsterSpec`) dipisahkan dari konfigurasi render (`RenderPreset`); pipeline memakai 2-pass orthographic CPU rasterizer untuk framing global stabil, shading & selective outline berbasis G-buffer, palet adaptif global ≤64 warna, dan penulisan output atomik.

**Tech Stack:** Rust (`rustc 1.98.1`, `edition = "2021"`), `serde`, `serde_json`, `schemars`, `thiserror`, `anyhow`, `glam`, `blake3`, `image` (0.25, PNG + lossless WebP), `rayon`, `clap` (derive), `ctrlc`.

**Spec:** [docs/superpowers/specs/2026-12-26-pixelsprite-design.md](file:///c:/Users/User/OneDrive/Desktop/project/pixelsprite/docs/superpowers/specs/2026-12-26-pixelsprite-design.md)

## Global Constraints

- Platform awal: Windows desktop lokal, headless native, tanpa dependensi GPU/window atau akses internet saat runtime.
- Sistem koordinat right-handed: `+Y` ke atas, `+Z` ke depan (kamera `front`), `+X` ke kiri karakter, tanah di `Y = 0`; kamera mengorbit berlawanan arah jarum jam (CCW) dilihat dari atas `+Y` (`0°`, `45°`, `90°`, `135°`, `180°`; opsional `8` arah).
- Preset default: 6 animasi (`idle`: 4, `walk`: 4, `attack`: 4, `hit`: 2, `death`: 4, `special`: 3) × 5 arah = **105 frame**; ukuran sprite `32×32`, `64×64` (default), atau `128×128`.
- 100% deterministik bit-for-bit untuk `(spec, preset, generator_version)` yang sama; tanpa efek temporal/acak per-frame; `seed` default hanya identitas metadata (variasi hanya aktif via `--vary-seed`).
- Palet global per monster maksimal **63 warna opak + 1 entri transparan** (warna outline ikut dihitung; warna hasil 3-tier shading dipertahankan persis bila total unik ≤ 63, kuantisasi adaptif deterministik aktif otomatis bila > 63); alpha biner default; RGB pixel transparan dinormalisasi ke `[0, 0, 0, 0]`.
- Pola Rust idiomatik (`rust-patterns`): `thiserror` di library crates, `anyhow` di CLI, tanpa `.unwrap()` di kode produksi, propagasi `Result` dengan `?`, `match` exhaustive tanpa wildcard penyembunyi varian, dan lolos `cargo clippy --workspace --all-targets -- -D warnings`.

## Review Focus

1. **Path traversal / ID berbahaya di `MonsterSpec.id`** (mis. `../evil`, `a/b`, karakter ilegal Windows, atau string kosong) → harus ditolak oleh `validate_spec` di `pixelsprite-core` (Task 1).
2. **`mirror_x: true` pada bone non-sided (`eye`, `horn`) atau rotasi miring** → membalik posisi `X` dan rotasi `Y`/`Z` tanpa membalik winding segitiga menjadi *inside-out* dan tanpa merusak tag bone non-sided (Task 2).
3. **Pose lebar (`death` / ayunan senjata) menyusutkan `idle` atau outline 1px terpotong tepi sel** → framing global menyisakan ruang aman minimal 1px untuk outline di seluruh sisi sehingga nol clipping, serta mencatat `framing_warning` di `validation.json` bila `idle_height_ratio < 0.45` (Task 4).
4. **Total warna unik > 63 (mis. 25+ `palette_groups`)** → kuantisasi adaptif deterministik mereduksi warna opak ke ≤ 63 + 1 transparan tanpa panic, tetap menjaga indeks transparan & keterbacaan outline (Task 5).
5. **Paritas pixel PNG vs WebP lossless & kegagalan parsial saat batch** → dekode PNG dan WebP identik setelah normalisasi RGB transparan, pagination multi-page aktif jika melebihi batas halaman atlas, 1 spec rusak di batch 20 aset dilaporkan tanpa menghentikan 19 aset valid, dan `--resume` melewati aset valid yang `effective_hash`-nya cocok (Task 6 & Task 7).

---

### Task 1: Inisialisasi Git, Cargo Workspace, dan `pixelsprite-core`

**Files:**
- Create: `.gitignore`
- Create: `Cargo.toml`
- Create: `crates/pixelsprite-core/Cargo.toml`
- Create: `crates/pixelsprite-core/src/lib.rs`
- Create: `crates/pixelsprite-core/src/spec.rs`
- Create: `crates/pixelsprite-core/src/preset.rs`
- Create: `crates/pixelsprite-core/src/validate.rs`
- Create: `crates/pixelsprite-core/src/hash.rs`
- Test: `crates/pixelsprite-core/tests/core_tests.rs`

**Interfaces:**
- Consumes: —
- Produces:
  - `pub const SCHEMA_VERSION: u32 = 1;`
  - `pub const GENERATOR_VERSION: &str = env!("CARGO_PKG_VERSION");`
  - `pub enum CoreError` (`thiserror`)
  - `pub enum Archetype { Biped, Quadruped, Flying, Blob }`
  - `pub enum ShapeKind { Sphere, Ellipsoid, Box, RoundedBox, Cylinder, Capsule, Cone, Torus, Prism }`
  - `pub enum BoneTag { Root, Torso, Head, ArmL, ArmR, LegL, LegR, WingL, WingR, Tail, Eye, Horn, Weapon }`
  - `pub enum OutlineMode { Full, SilhouetteOnly, None }`
  - `pub enum OutlineStyle { TintedDark, SingleDarkInk }`
  - `pub enum AnimationKind { Idle, Walk, Attack, Hit, Death, Special }`
  - `pub struct MonsterSpec { pub schema_version: u32, pub id: String, pub archetype: Archetype, pub seed: u64, pub palette_groups: BTreeMap<String, String>, pub parts: Vec<PartSpec> }`
  - `pub struct PartSpec { pub id: String, pub shape: ShapeKind, pub bone: BoneTag, pub pos: [f32; 3], pub rot: [f32; 3], pub size: [f32; 3], pub mat: String, pub mirror_x: bool, pub outline: OutlineMode, pub pivot_override: Option<[f32; 3]> }`
  - `pub struct DirectionSpec { pub name: String, pub yaw_deg: f32 }`
  - `pub struct AnimationPreset { pub kind: AnimationKind, pub frame_count: u32, pub frame_duration_ms: u32, pub loop_anim: bool }`
  - `pub struct RenderPreset { pub sprite_size: u32, pub camera_elevation_deg: f32, pub directions: Vec<DirectionSpec>, pub animations: Vec<AnimationPreset>, pub outline_style: OutlineStyle, pub single_ink_color: [u8; 3], pub max_opaque_colors: usize, pub max_atlas_dim: u32, pub margin_bottom_px: u32, pub margin_top_px: u32, pub margin_side_px: u32, pub vary_seed: bool }`
  - `pub fn parse_hex_color(hex: &str) -> Result<[u8; 3], CoreError>`
  - `pub fn validate_spec(spec: &MonsterSpec) -> Result<(), CoreError>`
  - `pub fn validate_preset(preset: &RenderPreset) -> Result<(), CoreError>`
  - `pub fn spec_hash(spec: &MonsterSpec) -> Result<String, CoreError>`
  - `pub fn effective_hash(spec: &MonsterSpec, preset: &RenderPreset, generator_version: &str) -> Result<String, CoreError>`
  - `pub fn apply_seed_variation(spec: &MonsterSpec) -> Result<MonsterSpec, CoreError>`
  - `pub fn default_directions_5() -> Vec<DirectionSpec>`
  - `pub fn default_directions_8() -> Vec<DirectionSpec>`
  - `pub fn default_animations() -> Vec<AnimationPreset>`
  - `impl Default for RenderPreset`

Semua struct/enum schema diturunkan `Serialize, Deserialize, JsonSchema` (`serde` `rename_all = "snake_case"`), memakai `#[serde(default)]` pada field opsional (`seed`, `rot`, `mirror_x`, `outline`, `pivot_override`) agar blueprint JSON tetap ringkas.

- [ ] **Step 1: Inisialisasi repo Git, `.gitignore`, dan root `Cargo.toml` workspace**
  Buat `.gitignore` (`/target`, `/output`), inisialisasi workspace dengan 7 member crate yang akan diisi bertahap (`pixelsprite-core` terlebih dahulu atau semua stub Cargo.toml kosong — buat hanya `pixelsprite-core` dulu agar compile bersih), dan versi workspace dependencies di `[workspace.dependencies]` (`serde`, `serde_json`, `schemars`, `thiserror`, `anyhow`, `glam`, `blake3`, `image = { version = "0.25", default-features = false, features = ["png", "webp"] }`, `rayon`, `clap = { version = "4", features = ["derive"] }`, `ctrlc`). Jalankan `git init`.

- [ ] **Step 2: Tulis unit/integration test yang gagal di `crates/pixelsprite-core/tests/core_tests.rs`**

```rust
use pixelsprite_core::*;

#[test]
fn parses_compact_example_spec_from_design_doc() {
    let json = r#"{
      "schema_version": 1,
      "id": "imp_001",
      "archetype": "biped",
      "palette_groups": { "skin": "#8a3b4f", "eye": "#ffe066" },
      "parts": [
        { "id": "body", "shape": "ellipsoid", "bone": "torso", "pos": [0, 0.55, 0], "size": [0.48, 0.52, 0.36], "mat": "skin" },
        { "id": "eye", "shape": "sphere", "bone": "eye", "pos": [0.11, 1.02, 0.20], "size": [0.09, 0.10, 0.06], "mat": "eye", "mirror_x": true, "outline": "none" }
      ]
    }"#;
    let spec: MonsterSpec = serde_json::from_str(json).expect("valid json");
    assert!(validate_spec(&spec).is_ok());
    assert_eq!(spec.seed, 0);
    assert_eq!(spec.parts[0].outline, OutlineMode::Full);
    assert!(!spec.parts[0].mirror_x);
}

#[test]
fn rejects_path_traversal_and_invalid_windows_ids() {
    for bad_id in ["", ".", "..", "../evil", "a/b", "a\\b", "bad:name", "name*"] {
        let mut spec = minimal_valid_spec();
        spec.id = bad_id.to_string();
        assert!(validate_spec(&spec).is_err(), "expected error for id {bad_id:?}");
    }
}

#[test]
fn default_preset_produces_105_frames_and_deterministic_hashes() {
    let preset = RenderPreset::default();
    assert!(validate_preset(&preset).is_ok());
    assert_eq!(preset.sprite_size, 64);
    assert_eq!(preset.directions.len(), 5);
    assert_eq!(preset.max_opaque_colors, 63);
    let total: u32 = preset.animations.iter().map(|a| a.frame_count).sum::<u32>() * preset.directions.len() as u32;
    assert_eq!(total, 105);

    let spec = minimal_valid_spec();
    let h1 = effective_hash(&spec, &preset, "0.1.0").expect("hash");
    let h2 = effective_hash(&spec, &preset, "0.1.0").expect("hash");
    let h3 = effective_hash(&spec, &preset, "0.2.0").expect("hash");
    assert_eq!(h1, h2);
    assert_ne!(h1, h3);
}

#[test]
fn seed_variation_is_deterministic_and_preserves_valid_hex() {
    let mut s1 = minimal_valid_spec();
    s1.seed = 99;
    let v1 = apply_seed_variation(&s1).expect("vary");
    let v2 = apply_seed_variation(&s1).expect("vary");
    assert_eq!(v1.palette_groups, v2.palette_groups);
    assert!(validate_spec(&v1).is_ok());
}
```

Tambahkan juga test validasi: `schema_version != 1`, `size <= 0` atau `NaN`/`Inf`, `mat` tidak ada di `palette_groups`, `part.id` duplikat, `sprite_size` bukan `{32, 64, 128}`, dan `max_opaque_colors == 0 || > 63`.

- [ ] **Step 3: Jalankan test untuk memastikan gagal**
  Run: `cargo test -p pixelsprite-core`
  Expected: FAIL karena modul/tipe belum diimplementasikan.

- [ ] **Step 4: Implementasikan `pixelsprite-core`**
  - `validate_spec`: cek `schema_version == SCHEMA_VERSION`, `id` hanya `[a-zA-Z0-9_-]` dan non-kosong (maks 64 char), `palette_groups` non-kosong dan semua hex valid (`#RRGGBB`), `parts` non-kosong, `part.id` unik, `size` positif & terhingga (`0.01..=5.0`), `pos` terhingga (`-5.0..=5.0`), `rot` terhingga (`-360.0..=360.0`), `part.mat` terdaftar.
  - `effective_hash`: serialisasi canonical JSON (`BTreeMap`) untuk `spec` + `preset` + `generator_version`, lalu hash dengan `blake3::hash`.
  - `apply_seed_variation`: pakai hash/PRNG deterministik kecil dari `spec.seed` (mis. SplitMix64) untuk menggeser hue (±12°) dan value (±6%) warna hex secara terukur tanpa dependensi `rand`.
  - `default_directions_5`: `front (0)`, `front_diag (45)`, `side (90)`, `back_diag (135)`, `back (180)`.
  - `default_directions_8`: tambah `side_r (270)`, `front_diag_r (315)`, `back_diag_r (225)` berurutan CCW (`0, 45, 90, 135, 180, 225, 270, 315`).
  - `default_animations`: `Idle(4, 200, true)`, `Walk(4, 130, true)`, `Attack(4, 100, false)`, `Hit(2, 120, false)`, `Death(4, 160, false)`, `Special(3, 140, false)`.

- [ ] **Step 5: Jalankan test dan pastikan lolos**
  Run: `cargo test -p pixelsprite-core`
  Expected: PASS.

- [ ] **Step 6: Commit**
  Run: `git add .gitignore Cargo.toml Cargo.lock crates/pixelsprite-core && git commit -m "feat(core): add monster spec schema, validation, presets, and deterministic hashing"`

---

### Task 2: `pixelsprite-mesh` — Generator Primitif 3D & `mirror_x`

**Files:**
- Modify: `Cargo.toml` (tambah member `crates/pixelsprite-mesh`)
- Create: `crates/pixelsprite-mesh/Cargo.toml`
- Create: `crates/pixelsprite-mesh/src/lib.rs`
- Create: `crates/pixelsprite-mesh/src/primitives.rs`
- Create: `crates/pixelsprite-mesh/src/mirror.rs`
- Test: `crates/pixelsprite-mesh/tests/mesh_tests.rs`

**Interfaces:**
- Consumes: `pixelsprite_core::{BoneTag, MonsterSpec, OutlineMode, ShapeKind, parse_hex_color}`
- Produces:
  - `pub enum MeshError` (`thiserror`)
  - `pub struct Vertex { pub pos: Vec3, pub normal: Vec3 }`
  - `pub struct Triangle { pub indices: [u32; 3] }`
  - `pub struct PartMesh { pub part_id: u16, pub name: String, pub bone: BoneTag, pub material_id: u16, pub outline: OutlineMode, pub pivot_override: Option<Vec3>, pub vertices: Vec<Vertex>, pub triangles: Vec<Triangle> }`
  - `pub struct MaterialEntry { pub id: u16, pub name: String, pub base_rgb: [u8; 3] }`
  - `pub struct MonsterMesh { pub parts: Vec<PartMesh>, pub materials: Vec<MaterialEntry> }`
  - `pub fn build_monster_mesh(spec: &MonsterSpec) -> Result<MonsterMesh, MeshError>`
  - `pub fn expand_mirror_bone(bone: BoneTag) -> BoneTag`
  - `pub fn mirror_euler_deg(rot: [f32; 3]) -> [f32; 3]`
  - `pub fn aabb_of(vertices: &[Vertex]) -> (Vec3, Vec3)`

- [ ] **Step 1: Tulis test yang gagal di `crates/pixelsprite-mesh/tests/mesh_tests.rs`**

```rust
use glam::Vec3;
use pixelsprite_core::*;
use pixelsprite_mesh::*;

#[test]
fn all_nine_primitives_produce_valid_closed_outward_normals() {
    let shapes = [
        ShapeKind::Sphere, ShapeKind::Ellipsoid, ShapeKind::Box,
        ShapeKind::RoundedBox, ShapeKind::Cylinder, ShapeKind::Capsule,
        ShapeKind::Cone, ShapeKind::Torus, ShapeKind::Prism,
    ];
    for shape in shapes {
        let spec = spec_with_single_part(shape, BoneTag::Torso, false);
        let mesh = build_monster_mesh(&spec).expect("mesh");
        let part = &mesh.parts[0];
        assert!(!part.vertices.is_empty());
        assert!(!part.triangles.is_empty());
        // Signed volume > 0 memastikan winding CCW keluar konsisten
        let signed_vol: f32 = part.triangles.iter().map(|t| {
            let a = part.vertices[t.indices[0] as usize].pos;
            let b = part.vertices[t.indices[1] as usize].pos;
            let c = part.vertices[t.indices[2] as usize].pos;
            a.dot(b.cross(c)) / 6.0
        }).sum();
        assert!(signed_vol > 0.0, "shape {shape:?} has inverted winding: {signed_vol}");
        for v in &part.vertices {
            assert!((v.normal.length() - 1.0).abs() < 1e-3);
        }
    }
}

#[test]
fn mirror_x_swaps_sided_bones_keeps_eye_horn_and_preserves_outward_winding() {
    assert_eq!(expand_mirror_bone(BoneTag::ArmL), BoneTag::ArmR);
    assert_eq!(expand_mirror_bone(BoneTag::LegR), BoneTag::LegL);
    assert_eq!(expand_mirror_bone(BoneTag::WingL), BoneTag::WingR);
    assert_eq!(expand_mirror_bone(BoneTag::Eye), BoneTag::Eye);
    assert_eq!(expand_mirror_bone(BoneTag::Horn), BoneTag::Horn);

    let mut spec = spec_with_single_part(ShapeKind::Cone, BoneTag::Horn, true);
    spec.parts[0].pos = [0.14, 1.24, 0.0];
    spec.parts[0].rot = [10.0, 15.0, -25.0];
    let mesh = build_monster_mesh(&spec).expect("mesh");
    assert_eq!(mesh.parts.len(), 2);
    assert_eq!(mesh.parts[0].bone, BoneTag::Horn);
    assert_eq!(mesh.parts[1].bone, BoneTag::Horn);
    let (min_l, max_l) = aabb_of(&mesh.parts[0].vertices);
    let (min_r, max_r) = aabb_of(&mesh.parts[1].vertices);
    let cx_l = (min_l.x + max_l.x) * 0.5;
    let cx_r = (min_r.x + max_r.x) * 0.5;
    assert!((cx_l + cx_r).abs() < 1e-4);

    // Hitung volume bertanda terhadap centroid lokal part hasil mirror
    let c = (min_r + max_r) * 0.5;
    let p = &mesh.parts[1];
    let vol: f32 = p.triangles.iter().map(|t| {
        let a = p.vertices[t.indices[0] as usize].pos - c;
        let b = p.vertices[t.indices[1] as usize].pos - c;
        let d = p.vertices[t.indices[2] as usize].pos - c;
        a.dot(b.cross(d)) / 6.0
    }).sum();
    assert!(vol > 0.0, "mirrored part winding flipped: {vol}");
    assert_eq!(mirror_euler_deg([10.0, 15.0, -25.0]), [10.0, -15.0, 25.0]);
}
```

- [ ] **Step 2: Jalankan test untuk memastikan gagal**
  Run: `cargo test -p pixelsprite-mesh`
  Expected: FAIL karena crate belum ada.

- [ ] **Step 3: Implementasikan `pixelsprite-mesh`**
  - Bangun 9 primitif secara prosedural dengan ukuran dinormalisasi ke bounding box `size = [sx, sy, sz]` yang berpusat di `(0, 0, 0)` sebelum diterapkan `rot` (Euler XYZ derajat via `glam::Quat::from_euler(EulerRot::XYZ, ...)`) dan translasi `pos`.
  - Untuk `mirror_x`: alih-alih me-reflect vertex hasil transform (yang membalik determinan/winding), bangun part duplikat dari primitif yang sama dengan `pos = [-pos.x, pos.y, pos.z]`, `rot = mirror_euler_deg(rot)`, `pivot_override` di-flip pada `X` jika ada, dan `bone = expand_mirror_bone(bone)`. Ini menjamin winding segitiga selalu CCW keluar dan normal valid.
  - Gunakan `BTreeMap` saat memetakan `mat` name → `material_id` agar ID material deterministik.
  - Tessellation default ringkas & bersih untuk target sprite 32–128 px (mis. sphere/ellipsoid 12×8, capsule 10 segmen, cylinder/cone/prism 10/6 segmen, torus 12×8).

- [ ] **Step 4: Jalankan test dan pastikan lolos**
  Run: `cargo test -p pixelsprite-mesh`
  Expected: PASS.

- [ ] **Step 5: Commit**
  Run: `git add Cargo.toml Cargo.lock crates/pixelsprite-mesh && git commit -m "feat(mesh): add procedural 3D primitives and winding-safe mirror_x expansion"`

---

### Task 3: `pixelsprite-rig` — Auto-Rigging 4 Arketipe & Pose Stateless 6 Animasi

**Files:**
- Modify: `Cargo.toml` (tambah member `crates/pixelsprite-rig`)
- Create: `crates/pixelsprite-rig/Cargo.toml`
- Create: `crates/pixelsprite-rig/src/lib.rs`
- Create: `crates/pixelsprite-rig/src/rig.rs`
- Create: `crates/pixelsprite-rig/src/anim.rs`
- Test: `crates/pixelsprite-rig/tests/rig_tests.rs`

**Interfaces:**
- Consumes: `pixelsprite_core::{AnimationKind, Archetype, BoneTag}`, `pixelsprite_mesh::{MonsterMesh, aabb_of}`
- Produces:
  - `pub struct BoneTransform { pub translation: Vec3, pub rotation_euler_deg: Vec3, pub scale: Vec3 }`
  - `pub struct RigBone { pub tag: BoneTag, pub parent: Option<BoneTag>, pub pivot: Vec3 }`
  - `pub struct PartAttachment { pub part_index: usize, pub bone: BoneTag, pub is_front_leg: bool }`
  - `pub struct MonsterRig { pub archetype: Archetype, pub bones: Vec<RigBone>, pub part_bones: Vec<PartAttachment> }`
  - `pub struct EvaluatedPose { pub part_matrices: Vec<Mat4> }`
  - `pub fn build_rig(archetype: Archetype, mesh: &MonsterMesh) -> MonsterRig`
  - `pub fn evaluate_pose(rig: &MonsterRig, anim: AnimationKind, normalized_t: f32) -> EvaluatedPose`
  - `pub fn normalized_frame_t(frame_index: u32, frame_count: u32, loop_anim: bool) -> f32`

- [ ] **Step 1: Tulis test yang gagal di `crates/pixelsprite-rig/tests/rig_tests.rs`**

```rust
use glam::Vec3;
use pixelsprite_core::*;
use pixelsprite_mesh::build_monster_mesh;
use pixelsprite_rig::*;

#[test]
fn normalized_frame_t_never_duplicates_loop_endpoints() {
    assert!((normalized_frame_t(0, 4, true) - 0.0).abs() < 1e-6);
    assert!((normalized_frame_t(3, 4, true) - 0.75).abs() < 1e-6);
    assert!((normalized_frame_t(0, 4, false) - 0.0).abs() < 1e-6);
    assert!((normalized_frame_t(3, 4, false) - 1.0).abs() < 1e-6);
    assert!((normalized_frame_t(0, 1, false) - 0.0).abs() < 1e-6);
}

#[test]
fn weapon_attaches_to_arm_r_when_present_or_falls_back_to_torso() {
    let spec_with_arm = biped_with_arm_r_and_weapon();
    let mesh = build_monster_mesh(&spec_with_arm).expect("mesh");
    let rig = build_rig(Archetype::Biped, &mesh);
    let weapon_bone = rig.bones.iter().find(|b| b.tag == BoneTag::Weapon).expect("weapon bone");
    assert_eq!(weapon_bone.parent, Some(BoneTag::ArmR));

    let spec_no_arm = biped_without_arms_with_weapon();
    let mesh2 = build_monster_mesh(&spec_no_arm).expect("mesh");
    let rig2 = build_rig(Archetype::Biped, &mesh2);
    let weapon_bone2 = rig2.bones.iter().find(|b| b.tag == BoneTag::Weapon).expect("weapon bone");
    assert_eq!(weapon_bone2.parent, Some(BoneTag::Torso));
}

#[test]
fn pose_evaluation_is_stateless_and_all_archetypes_animate() {
    for arch in [Archetype::Biped, Archetype::Quadruped, Archetype::Flying, Archetype::Blob] {
        let spec = minimal_spec_for_archetype(arch);
        let mesh = build_monster_mesh(&spec).expect("mesh");
        let rig = build_rig(arch, &mesh);
        let p_direct = evaluate_pose(&rig, AnimationKind::Walk, 0.5);
        let _ = evaluate_pose(&rig, AnimationKind::Death, 1.0);
        let p_after = evaluate_pose(&rig, AnimationKind::Walk, 0.5);
        assert_eq!(p_direct.part_matrices.len(), mesh.parts.len());
        for (a, b) in p_direct.part_matrices.iter().zip(p_after.part_matrices.iter()) {
            assert!((*a - *b).abs_diff_eq(glam::Mat4::ZERO, 1e-6));
        }
        // Pastikan animasi walk benar-benar menghasilkan perbedaan pose dari t=0 ke t=0.25
        let p0 = evaluate_pose(&rig, AnimationKind::Walk, 0.0);
        let p1 = evaluate_pose(&rig, AnimationKind::Walk, 0.25);
        assert!(p0.part_matrices.iter().zip(p1.part_matrices.iter()).any(|(a, b)| !(*a - *b).abs_diff_eq(glam::Mat4::ZERO, 1e-4)));
    }
}
```

- [ ] **Step 2: Jalankan test untuk memastikan gagal**
  Run: `cargo test -p pixelsprite-rig`
  Expected: FAIL karena crate belum ada.

- [ ] **Step 3: Implementasikan `pixelsprite-rig`**
  - Hierarki parent tulang sesuai spec: `Root` → `Torso` → `Head` → `{Eye, Horn}`; `Torso` → `{ArmL, ArmR, WingL, WingR, LegL, LegR, Tail}`; `Weapon` → `ArmR` jika ada part `ArmR`, fallback ke `Torso`.
  - Pivot sendi otomatis dari AABB part (atau `pivot_override` bila diset): `Arm`/`Leg`/`Wing` di sisi atas (bahu/pinggul), `Head` di dasar kepala, `Tail` di belakang-tengah (`min.z`), `Torso` di pusat massa.
  - Untuk `Quadruped`, tandai `is_front_leg = (part_center_z >= torso_center_z)` agar gaya berjalan *diagonal gait* otomatis tanpa tag ekstra.
  - `evaluate_pose`: fungsi murni menghitung local transform tiap tulang (rotasi di sekitar `pivot`: `T(pivot) * R * S * T(-pivot)`) lalu mengalikan rantai parent→child ke setiap part. Cakup 4 arketipe × 6 animasi (`Idle`, `Walk`, `Attack`, `Hit`, `Death`, `Special`), termasuk squash-and-stretch volume-preserving untuk `Blob` (`sx = sz = 1 / sqrt(sy)`), kepakan sayap untuk `Flying`, dan *in-place* walk tanpa translasi global.

- [ ] **Step 4: Jalankan test dan pastikan lolos**
  Run: `cargo test -p pixelsprite-rig`
  Expected: PASS.

- [ ] **Step 5: Commit**
  Run: `git add Cargo.toml Cargo.lock crates/pixelsprite-rig && git commit -m "feat(rig): add 4-archetype auto-rigging and stateless 6-animation evaluator"`

---

### Task 4: `pixelsprite-render` — 2-Pass Orthographic CPU Rasterizer & Global Framing

**Files:**
- Modify: `Cargo.toml` (tambah member `crates/pixelsprite-render`)
- Create: `crates/pixelsprite-render/Cargo.toml`
- Create: `crates/pixelsprite-render/src/lib.rs`
- Create: `crates/pixelsprite-render/src/camera.rs`
- Create: `crates/pixelsprite-render/src/raster.rs`
- Test: `crates/pixelsprite-render/tests/render_tests.rs`

**Interfaces:**
- Consumes: `pixelsprite_core::{AnimationKind, DirectionSpec, OutlineMode, RenderPreset}`, `pixelsprite_mesh::{MonsterMesh}`, `pixelsprite_rig::{EvaluatedPose, MonsterRig, evaluate_pose, normalized_frame_t}`
- Produces:
  - `pub struct GBuffer { pub width: u32, pub height: u32, pub color_base: Vec<[u8; 3]>, pub depth: Vec<f32>, pub normal: Vec<Vec3>, pub material_id: Vec<u16>, pub part_id: Vec<u16>, pub outline_mode: Vec<OutlineMode>, pub alpha: Vec<u8> }`
  - `pub struct GlobalFraming { pub scale_px_per_unit: f32, pub pivot_px: [i32; 2], pub world_bounds_min: Vec3, pub world_bounds_max: Vec3, pub idle_height_px: f32, pub idle_height_ratio: f32, pub framing_warning: Option<String> }`
  - `pub struct CameraBasis { pub yaw_deg: f32, pub elevation_deg: f32, pub view_matrix: Mat4 }`
  - `pub struct RenderedFrame { pub animation: AnimationKind, pub direction: DirectionSpec, pub frame_index: u32, pub gbuffer: GBuffer }`
  - `pub fn camera_basis(yaw_deg: f32, elevation_deg: f32) -> CameraBasis`
  - `pub fn compute_global_framing(mesh: &MonsterMesh, rig: &MonsterRig, preset: &RenderPreset) -> GlobalFraming`
  - `pub fn rasterize_pose(mesh: &MonsterMesh, pose: &EvaluatedPose, camera: &CameraBasis, framing: &GlobalFraming, sprite_size: u32) -> GBuffer`
  - `pub fn render_all_frames(mesh: &MonsterMesh, rig: &MonsterRig, preset: &RenderPreset) -> (GlobalFraming, Vec<RenderedFrame>)`

- [ ] **Step 1: Tulis test yang gagal di `crates/pixelsprite-render/tests/render_tests.rs`**

```rust
use pixelsprite_core::*;
use pixelsprite_mesh::build_monster_mesh;
use pixelsprite_render::*;
use pixelsprite_rig::build_rig;

#[test]
fn camera_orbit_is_ccw_from_above() {
    let front = camera_basis(0.0, 0.0);
    let side = camera_basis(90.0, 0.0);
    // Titik di +X (kiri karakter) pada front tampil di kanan layar (+view_x)
    let p_front = front.view_matrix.transform_point3(glam::Vec3::X);
    assert!(p_front.x > 0.9);
    // Pada yaw 90° (melihat dari +X), +X mengarah ke kamera (+view_z)
    let p_side = side.view_matrix.transform_point3(glam::Vec3::X);
    assert!(p_side.z > 0.9);
}

#[test]
fn global_framing_prevents_clipping_and_leaves_1px_outline_margin() {
    let spec = sample_biped_spec();
    let preset = RenderPreset::default();
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(spec.archetype, &mesh);
    let (framing, frames) = render_all_frames(&mesh, &rig, &preset);
    assert_eq!(frames.len(), 105);
    assert_eq!(framing.pivot_px[0], (preset.sprite_size / 2) as i32);
    assert_eq!(framing.pivot_px[1], (preset.sprite_size - preset.margin_bottom_px) as i32);
    for f in &frames {
        let g = &f.gbuffer;
        let mut opaque_count = 0usize;
        for y in 0..g.height {
            for x in 0..g.width {
                let a = g.alpha[(y * g.width + x) as usize];
                if a > 0 {
                    opaque_count += 1;
                    // Minimal 1px kosong di semua tepi untuk selective outline
                    assert!(x >= 1 && x < g.width - 1 && y >= 1 && y < g.height - 1,
                        "pixel touched border in {:?} {} frame {} at ({x},{y})",
                        f.animation, f.direction.name, f.frame_index);
                }
            }
        }
        assert!(opaque_count > 0, "empty frame {:?} {}", f.animation, f.direction.name);
    }
}

#[test]
fn emits_framing_warning_when_wide_pose_shrinks_idle_below_45_percent() {
    let spec = biped_with_extreme_long_weapon();
    let preset = RenderPreset::default();
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(spec.archetype, &mesh);
    let framing = compute_global_framing(&mesh, &rig, &preset);
    assert!(framing.idle_height_ratio < 0.45);
    assert!(framing.framing_warning.is_some());
}
```

- [ ] **Step 2: Jalankan test untuk memastikan gagal**
  Run: `cargo test -p pixelsprite-render`
  Expected: FAIL karena crate belum ada.

- [ ] **Step 3: Implementasikan `pixelsprite-render`**
  - `camera_basis(yaw_deg, elevation_deg)`: kamera di posisi `(sin(yaw)*cos(el), sin(el), cos(yaw)*cos(el))` menghadap `(0, 0, 0)` dengan up `(0, 1, 0)`, menggunakan `Mat4::look_at_rh`. Verifikasi tanda `+X` tampil di kanan layar saat `front (0°)` dan kamera mengorbit CCW dilihat dari atas `+Y`.
  - `compute_global_framing`: Pass 1 memproyeksikan seluruh vertex dari semua `(anim, frame, direction)` ke koordinat view relatif terhadap origin `(0, 0, 0)`. Hitung rentang maksimum ke kiri/kanan dari sumbu pusat X (`max_abs_x`), ke atas (`max_y`), dan ke bawah (`min_y`). Gunakan rentang vertikal total `max_y - min_y.min(0.0)` dan horizontal `2.0 * max_abs_x` untuk memilih satu `scale_px_per_unit` terkecil yang muat dalam area aman sel (margin minimal `max(margin_*, 1)` px agar 1px outline tidak terpotong). Set `pivot_px[0] = (sprite_size / 2) as i32`; set `pivot_px[1] = (sprite_size - preset.margin_bottom_px) as i32` bila `min_y >= 0`, atau geser naik secukupnya (`floor((sprite_size - margin_bottom_px) + min_y * scale_px_per_unit)`) bila ada pose yang sedikit turun di bawah `Y = 0` agar skala monster tidak menyusut drastis. Hitung `idle_height_ratio = idle_height_px / sprite_size as f32` dan isi `framing_warning` bila `< 0.45`.
  - `rasterize_pose`: backface culling (segitiga menghadap kamera), interpolasi barycentric dengan normal yang dirotasi & dinormalisasi (dalam view-space agar pencahayaan kamera mudah di Task 5), Z-buffer (`view_z` lebih dekat menang), dan *tie-breaking* deterministik.

- [ ] **Step 4: Jalankan test dan pastikan lolos**
  Run: `cargo test -p pixelsprite-render`
  Expected: PASS.

- [ ] **Step 5: Commit**
  Run: `git add Cargo.toml Cargo.lock crates/pixelsprite-render && git commit -m "feat(render): add 2-pass orthographic CPU rasterizer with locked global framing"`

---

### Task 5: `pixelsprite-pixel` — Toon Shading, Selective 1px Outline & Global Palette ≤64

**Files:**
- Modify: `Cargo.toml` (tambah member `crates/pixelsprite-pixel`)
- Create: `crates/pixelsprite-pixel/Cargo.toml`
- Create: `crates/pixelsprite-pixel/src/lib.rs`
- Create: `crates/pixelsprite-pixel/src/shading.rs`
- Create: `crates/pixelsprite-pixel/src/outline.rs`
- Create: `crates/pixelsprite-pixel/src/palette.rs`
- Test: `crates/pixelsprite-pixel/tests/pixel_tests.rs`

**Interfaces:**
- Consumes: `pixelsprite_core::{AnimationKind, DirectionSpec, OutlineMode, OutlineStyle, RenderPreset}`, `pixelsprite_render::{GBuffer, RenderedFrame}`
- Produces:
  - `pub struct PixelFrame { pub animation: AnimationKind, pub direction: DirectionSpec, pub frame_index: u32, pub width: u32, pub height: u32, pub rgba: Vec<[u8; 4]> }`
  - `pub struct QuantizedSpriteSet { pub frames: Vec<PixelFrame>, pub palette: Vec<[u8; 4]>, pub transparent_index: usize, pub quantized: bool }`
  - `pub fn shade_and_outline(gbuffer: &GBuffer, preset: &RenderPreset) -> Vec<[u8; 4]>`
  - `pub fn quantize_global_palette(frames: Vec<PixelFrame>, max_opaque_colors: usize) -> QuantizedSpriteSet`
  - `pub fn process_frames(rendered: &[RenderedFrame], preset: &RenderPreset) -> QuantizedSpriteSet`

- [ ] **Step 1: Tulis test yang gagal di `crates/pixelsprite-pixel/tests/pixel_tests.rs`**

```rust
use std::collections::BTreeSet;
use pixelsprite_core::*;
use pixelsprite_mesh::build_monster_mesh;
use pixelsprite_pixel::*;
use pixelsprite_render::render_all_frames;
use pixelsprite_rig::build_rig;

#[test]
fn three_tier_shading_preserves_exact_colors_when_under_palette_budget() {
    let spec = small_spec_with_3_materials(); // 3 mat × 3 tier + max 3 outline = ≤ 12 warna
    let preset = RenderPreset::default();
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(spec.archetype, &mesh);
    let (_framing, rendered) = render_all_frames(&mesh, &rig, &preset);
    let set = process_frames(&rendered, &preset);
    assert!(!set.quantized);
    assert!(set.palette.len() <= 64);
    assert_eq!(set.palette[set.transparent_index], [0, 0, 0, 0]);
    for f in &set.frames {
        for px in &f.rgba {
            assert!(px[3] == 0 || px[3] == 255);
            if px[3] == 0 {
                assert_eq!(*px, [0, 0, 0, 0]);
            }
        }
    }
}

#[test]
fn adaptive_quantizer_caps_over_63_opaque_colors_deterministically() {
    let mut frames = Vec::new();
    let mut rgba = vec![[0, 0, 0, 0]; 16 * 16];
    // 100 warna opak unik (> 63)
    for i in 0..100usize {
        rgba[i] = [((i * 17) % 256) as u8, ((i * 31) % 256) as u8, ((i * 53) % 256) as u8, 255];
    }
    frames.push(PixelFrame {
        animation: AnimationKind::Idle,
        direction: DirectionSpec { name: "front".into(), yaw_deg: 0.0 },
        frame_index: 0, width: 16, height: 16, rgba,
    });
    let q1 = quantize_global_palette(frames.clone(), 63);
    let q2 = quantize_global_palette(frames, 63);
    assert!(q1.quantized);
    assert_eq!(q1.palette, q2.palette);
    assert_eq!(q1.frames[0].rgba, q2.frames[0].rgba);
    let unique_opaque: BTreeSet<[u8; 4]> = q1.frames[0].rgba.iter().copied().filter(|p| p[3] == 255).collect();
    assert!(unique_opaque.len() <= 63);
}

#[test]
fn outline_none_protects_eye_pixels_from_interior_dark_lines() {
    let mut g = solid_quad_gbuffer(12, 12, [200, 100, 100], OutlineMode::Full);
    // Letakkan "mata" 2×2 terang di tengah dengan OutlineMode::None
    for y in 5..=6 {
        for x in 5..=6 {
            let idx = y * 12 + x;
            g.color_base[idx] = [255, 240, 100];
            g.material_id[idx] = 2;
            g.part_id[idx] = 2;
            g.outline_mode[idx] = OutlineMode::None;
            g.depth[idx] = g.depth[idx] + 0.5;
        }
    }
    let out = shade_and_outline(&g, &RenderPreset::default());
    // Seluruh 4 pixel mata tidak boleh digelapkan oleh outline
    for y in 5..=6 {
        for x in 5..=6 {
            let p = out[y * 12 + x];
            assert!(p[0] > 180 && p[1] > 160, "eye pixel darkened: {p:?}");
        }
    }
}
```

Tambahkan juga test untuk `OutlineStyle::SingleDarkInk` menghasilkan tepat `preset.single_ink_color` pada pixel outline siluet.

- [ ] **Step 2: Jalankan test untuk memastikan gagal**
  Run: `cargo test -p pixelsprite-pixel`
  Expected: FAIL karena crate belum ada.

- [ ] **Step 3: Implementasikan `pixelsprite-pixel`**
  - `shading.rs`: key light terikat kamera (view-space, dinormalisasi dari `(-0.5, 0.7, 0.5)`) + 3-tier `N·L` quantized (`shadow` bila `< 0.15`, `mid` bila `< 0.60`, `highlight` bila `>= 0.60`) dengan faktor warna deterministik (`shadow`: ~0.68× dengan sedikit cool shift, `mid`: 1.0×, `highlight`: ~1.18× clamped ke `0..=255`).
  - `outline.rs`: cek 4-neighbor (up/down/left/right). Pixel transparan yang bersebelahan dengan pixel opak ber-`OutlineMode != None` diberi **outline siluet 1px** (ambil warna dari tetangga terdekat dengan depth paling dekat). Pixel opak dengan `OutlineMode::Full` diberi **outline interior** jika bersebelahan dengan pixel opak lain yang berbeda `part_id` dan melewati ambang diskontinuitas depth atau normal (`dot < 0.5`), kecuali tetangga tersebut ber-`OutlineMode::None` (agar mata tidak tertimpa garis hitam). `OutlineStyle::TintedDark` menggelapkan warna dasar material (~0.28× dengan sedikit cool shift); `OutlineStyle::SingleDarkInk` memakai `preset.single_ink_color`.
  - `palette.rs`: kumpulkan histogram frekuensi warna opak di seluruh frame memakai `BTreeMap<[u8; 3], usize>`. Jika jumlah ≤ `max_opaque_colors`, simpan apa adanya (`quantized = false`). Jika >, jalankan **deterministic median-cut** (pilih box dengan rentang RGB terbesar, urutkan dengan tie-breaker RGB eksplisit, bagi dua sampai tepat `max_opaque_colors` entri), lalu petakan tiap pixel ke centroid terdekat (tie-break lexicographic RGB). Index `0` (atau akhir) selalu `[0, 0, 0, 0]` (`transparent_index = 0`). Normalkan semua pixel `alpha == 0` menjadi `[0, 0, 0, 0]`.

- [ ] **Step 4: Jalankan test dan pastikan lolos**
  Run: `cargo test -p pixelsprite-pixel`
  Expected: PASS.

- [ ] **Step 5: Commit**
  Run: `git add Cargo.toml Cargo.lock crates/pixelsprite-pixel && git commit -m "feat(pixel): add camera-locked toon shading, selective outline, and deterministic global palette"`

---

### Task 6: `pixelsprite-export` — Atlas Packer, PNG/WebP Lossless, Metadata, Validator & `preview.html`

**Files:**
- Modify: `Cargo.toml` (tambah member `crates/pixelsprite-export`)
- Create: `crates/pixelsprite-export/Cargo.toml`
- Create: `crates/pixelsprite-export/src/lib.rs`
- Create: `crates/pixelsprite-export/src/atlas.rs`
- Create: `crates/pixelsprite-export/src/preview.rs`
- Create: `crates/pixelsprite-export/src/validate.rs`
- Test: `crates/pixelsprite-export/tests/export_tests.rs`

**Interfaces:**
- Consumes: `pixelsprite_core::{AnimationKind, MonsterSpec, RenderPreset, SCHEMA_VERSION, GENERATOR_VERSION, spec_hash}`, `pixelsprite_render::GlobalFraming`, `pixelsprite_pixel::QuantizedSpriteSet`
- Produces:
  - `pub enum ExportError` (`thiserror`)
  - `pub struct RectMeta { pub x: u32, pub y: u32, pub w: u32, pub h: u32 }`
  - `pub struct PivotMeta { pub x: i32, pub y: i32 }`
  - `pub struct AtlasPageMeta { pub page: u32, pub w: u32, pub h: u32, pub png: String, pub webp: String }`
  - `pub struct FrameMeta { pub animation: AnimationKind, pub direction: String, pub frame_index: u32, pub page: u32, pub rect: RectMeta, pub pivot: PivotMeta }`
  - `pub struct ValidationReport { pub ok: bool, pub frame_count: usize, pub expected_frame_count: usize, pub palette_colors: usize, pub png_webp_parity: bool, pub empty_frames: usize, pub clipped_frames: usize, pub framing_warning: Option<String>, pub idle_height_ratio: f32, pub png_bytes: u64, pub webp_bytes: u64, pub duration_ms: u64, pub errors: Vec<String> }`
  - `pub struct ExportResult { pub output_dir: PathBuf, pub metadata_path: PathBuf, pub validation: ValidationReport }`
  - `pub fn normalize_transparent_rgb(rgba: &mut [[u8; 4]])`
  - `pub fn verify_png_webp_parity(png_bytes: &[u8], webp_bytes: &[u8]) -> Result<bool, ExportError>`
  - `pub fn pack_and_export(spec: &MonsterSpec, preset: &RenderPreset, framing: &GlobalFraming, sprites: &QuantizedSpriteSet, effective_hash: &str, duration_ms: u64, output_dir: &Path) -> Result<ExportResult, ExportError>`

- [ ] **Step 1: Tulis test yang gagal di `crates/pixelsprite-export/tests/export_tests.rs`**

```rust
use std::path::PathBuf;
use pixelsprite_core::*;
use pixelsprite_export::*;
use pixelsprite_mesh::build_monster_mesh;
use pixelsprite_pixel::process_frames;
use pixelsprite_render::render_all_frames;
use pixelsprite_rig::build_rig;

#[test]
fn exports_complete_atomic_bundle_with_png_webp_parity() {
    let dir = temp_test_dir("export_single");
    let spec = sample_biped_spec();
    let preset = RenderPreset::default();
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(spec.archetype, &mesh);
    let (framing, rendered) = render_all_frames(&mesh, &rig, &preset);
    let sprites = process_frames(&rendered, &preset);
    let hash = effective_hash(&spec, &preset, GENERATOR_VERSION).expect("hash");

    let res = pack_and_export(&spec, &preset, &framing, &sprites, &hash, 12, &dir).expect("export");
    assert!(res.validation.ok);
    assert!(res.validation.png_webp_parity);
    assert_eq!(res.validation.frame_count, 105);
    assert!(res.validation.palette_colors <= 64);

    for f in ["config.json", "atlas.png", "atlas.webp", "metadata.json", "palette.png", "validation.json", "preview.html"] {
        assert!(dir.join(f).is_file(), "missing output file {f}");
    }
    let meta: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("metadata.json")).expect("read")).expect("json");
    assert_eq!(meta["effective_hash"], hash);
    assert_eq!(meta["frames"].as_array().expect("frames").len(), 105);
}

#[test]
fn paginates_atlas_when_max_atlas_dim_is_exceeded() {
    let dir = temp_test_dir("export_multipage");
    let spec = sample_biped_spec();
    let mut preset = RenderPreset::default();
    preset.max_atlas_dim = 256; // 4×4 = 16 sel per halaman → 105 frame = 7 halaman
    let mesh = build_monster_mesh(&spec).expect("mesh");
    let rig = build_rig(spec.archetype, &mesh);
    let (framing, rendered) = render_all_frames(&mesh, &rig, &preset);
    let sprites = process_frames(&rendered, &preset);
    let hash = effective_hash(&spec, &preset, GENERATOR_VERSION).expect("hash");

    let res = pack_and_export(&spec, &preset, &framing, &sprites, &hash, 5, &dir).expect("export");
    assert!(res.validation.ok);
    assert!(dir.join("atlas_0.png").is_file());
    assert!(dir.join("atlas_1.webp").is_file());
    let meta: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("metadata.json")).expect("read")).expect("json");
    assert_eq!(meta["atlas_pages"].as_array().expect("pages").len(), 7);
}
```

- [ ] **Step 2: Jalankan test untuk memastikan gagal**
  Run: `cargo test -p pixelsprite-export`
  Expected: FAIL karena crate belum ada.

- [ ] **Step 3: Implementasikan `pixelsprite-export`**
  - `atlas.rs`: susun sel berukuran tetap (tanpa trim per frame). Jika semua muat di 1 halaman (`<= max_atlas_dim`), beri nama `atlas.png` / `atlas.webp`; jika butuh > 1 halaman, beri nama `atlas_{page}.png` / `atlas_{page}.webp`. Encode PNG via `image::codecs::png::PngEncoder` dan lossless WebP via `image::codecs::webp::WebPEncoder::new_lossless`.
  - `validate.rs`: `verify_png_webp_parity` mendekode keduanya ke RGBA, jalankan `normalize_transparent_rgb`, lalu bandingkan byte-for-byte. Hitung juga `empty_frames`, `clipped_frames` (pixel opak di border sel jika margin=0), `palette_colors`, ukuran file PNG/WebP, dan salin `framing.framing_warning`.
  - `preview.rs`: tulis `preview.html` mandiri (embed JSON metadata & relative link `atlas.png`, CSS `image-rendering: pixelated;`, kontrol animasi, arah, zoom `1x/2x/4x/8x`, play/pause, dan tombol step frame).
  - Penulisan atomik: tulis semua file ke direktori sibling sementara `<parent>/.tmp_<id>_<pid>`, fsync/close, lalu ganti `<output_dir>` secara bersih (jika `<output_dir>` sudah ada, rename lama ke backup sementara lalu rename baru dan hapus backup).
  - `metadata.json`: memuat seluruh field wajib dari spec (`schema_version`, `generator_version`, `asset_id`, `seed`, `spec_hash`, `effective_hash`, `sprite_size`, `atlas_pages`, `palette`, `camera`, `directions`, `animations`, `frames`).
  - `config.json` menyimpan `{ "spec": ..., "preset": ... }`; `palette.png` adalah strip horizontal `N×8` piksel agar mudah dilihat.

- [ ] **Step 4: Jalankan test dan pastikan lolos**
  Run: `cargo test -p pixelsprite-export`
  Expected: PASS.

- [ ] **Step 5: Commit**
  Run: `git add Cargo.toml Cargo.lock crates/pixelsprite-export && git commit -m "feat(export): add atomic PNG/WebP atlas exporter, pagination, validator, and preview.html"`

---

### Task 7: `pixelsprite-cli`, 4 Contoh Monster & Integration Tests End-to-End

**Files:**
- Modify: `Cargo.toml` (tambah member `crates/pixelsprite-cli`)
- Create: `crates/pixelsprite-cli/Cargo.toml`
- Create: `crates/pixelsprite-cli/src/main.rs`
- Create: `crates/pixelsprite-cli/src/pipeline.rs`
- Create: `crates/pixelsprite-cli/src/batch.rs`
- Create: `crates/pixelsprite-cli/src/gallery.rs`
- Create: `examples/monsters/imp_biped.json`
- Create: `examples/monsters/wolf_quadruped.json`
- Create: `examples/monsters/bat_flying.json`
- Create: `examples/monsters/slime_blob.json`
- Test: `crates/pixelsprite-cli/tests/cli_tests.rs`

**Interfaces:**
- Consumes: seluruh 6 library crate (`pixelsprite-core`, `-mesh`, `-rig`, `-render`, `-pixel`, `-export`)
- Produces: binary `pixelsprite` dengan subcommand:
  - `pixelsprite render <spec.json> --out <dir> [--preset <preset.json>] [--size 32|64|128] [--directions 5|8] [--outline tinted|ink] [--vary-seed] [--seed <u64>]`
  - `pixelsprite batch <input_dir> --out <dir> [--preset <preset.json>] [--size ...] [--directions ...] [--outline ...] [--vary-seed] [--resume] [--jobs <n>]`
  - `pixelsprite validate <spec.json>`
  - `pixelsprite schema [--example]` (mencetak JSON Schema `MonsterSpec` via `schemars::schema_for!` + contoh ringkas bila `--example`)

- [ ] **Step 1: Tulis 4 blueprint contoh monster di `examples/monsters/`**
  - `imp_biped.json`: iblis kecil bertanduk (`biped`, mata `outline: "none"`, `mirror_x: true`, senjata kecil di `arm_r`).
  - `wolf_quadruped.json`: serigala berkaki empat (`quadruped`, ekor, telinga/tanduk, 4 kaki otomatis depan/belakang).
  - `bat_flying.json`: kelelawar bersayap lebar (`flying`, `wing_l` + `mirror_x: true`, melayang di atas tanah).
  - `slime_blob.json`: slime jelly bertanduk/bermata (`blob`, squash-and-stretch).

- [ ] **Step 2: Tulis integration test end-to-end yang gagal di `crates/pixelsprite-cli/tests/cli_tests.rs`**

```rust
use std::process::Command;

#[test]
fn cli_render_is_deterministic_bit_for_bit() {
    let out1 = temp_test_dir("cli_det_1");
    let out2 = temp_test_dir("cli_det_2");
    run_cli(&["render", "../../examples/monsters/imp_biped.json", "--out", str(&out1)]);
    run_cli(&["render", "../../examples/monsters/imp_biped.json", "--out", str(&out2)]);
    assert_eq!(std::fs::read(out1.join("atlas.png")).unwrap(), std::fs::read(out2.join("atlas.png")).unwrap());
    assert_eq!(std::fs::read(out1.join("atlas.webp")).unwrap(), std::fs::read(out2.join("atlas.webp")).unwrap());
    assert_eq!(std::fs::read(out1.join("metadata.json")).unwrap(), std::fs::read(out2.join("metadata.json")).unwrap());
}

#[test]
fn cli_batch_isolates_broken_spec_and_resume_skips_completed_assets() {
    let input_dir = temp_test_dir("cli_batch_in");
    let out_dir = temp_test_dir("cli_batch_out");
    // Buat 20 monster valid (dari 4 arketipe) + 1 JSON rusak
    generate_20_valid_plus_1_broken(&input_dir);

    let output = run_cli_raw(&["batch", str(&input_dir), "--out", str(&out_dir)]);
    assert!(output.status.success(), "batch should succeed with partial failure report");
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(out_dir.join("batch_report.json")).unwrap()).unwrap();
    assert_eq!(report["succeeded"], 20);
    assert_eq!(report["failed"], 1);
    assert!(out_dir.join("index.html").is_file());

    // Resume harus melewati semua 20 aset valid
    run_cli(&["batch", str(&input_dir), "--out", str(&out_dir), "--resume"]);
    let report2: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(out_dir.join("batch_report.json")).unwrap()).unwrap();
    assert_eq!(report2["skipped"], 20);
    assert_eq!(report2["failed"], 1);
}

#[test]
fn cli_schema_outputs_valid_json_schema() {
    let out = run_cli(&["schema"]);
    let schema: serde_json::Value = serde_json::from_str(&out).expect("valid json schema");
    assert!(schema.get("properties").is_some());
}
```

- [ ] **Step 3: Jalankan test untuk memastikan gagal**
  Run: `cargo test -p pixelsprite-cli`
  Expected: FAIL karena crate belum ada.

- [ ] **Step 4: Implementasikan `pixelsprite-cli`**
  - `pipeline.rs`: merangkai `validate_spec` → (opsional `apply_seed_variation`) → `build_monster_mesh` → `build_rig` → `render_all_frames` → `process_frames` → `pack_and_export`.
  - `batch.rs`: scan `*.json` secara terurut deterministik, setup `AtomicBool` via `ctrlc`, jalankan dengan `rayon::ThreadPoolBuilder`, isolasi kegagalan per file (tangkap error tanpa panic), cetak progres `[done/total] id (ok|skipped|failed)`, cek `--resume` (bandingkan `effective_hash` di `<out>/<id>/metadata.json` dan `validation.json.ok == true`), dan tulis `batch_report.json` secara atomik.
  - `gallery.rs`: buat `index.html` sederhana yang menampilkan thumbnail & link ke `<id>/preview.html`, ukuran PNG vs WebP, jumlah warna palet, dan status validasi tiap monster.
  - `main.rs`: parsing `clap`, override preset dari flags CLI, kembalikan exit code non-zero pada `render`/`validate` gagal; pada `batch` selesaikan seluruh aset valid dan laporkan ringkasan (exit code 0 jika minimal tidak dibatalkan user, dan selalu cetak daftar aset yang gagal).

- [ ] **Step 5: Jalankan test dan pastikan lolos**
  Run: `cargo test -p pixelsprite-cli`
  Expected: PASS.

- [ ] **Step 6: Commit**
  Run: `git add Cargo.toml Cargo.lock crates/pixelsprite-cli examples && git commit -m "feat(cli): add render, batch, validate, schema commands and 4 example monsters"`

---

### Task 8: Kualitas Kode, Uji Lintas Workspace & Benchmark Release

**Files:**
- Modify: perbaikan minor jika ditemukan oleh `clippy` / `fmt`
- Create: `README.md` (cara pakai CLI singkat + hasil benchmark aktual terukur)

**Interfaces:**
- Consumes: binary release `target/release/pixelsprite.exe` dan `examples/monsters/*.json`
- Produces: workspace terverifikasi bersih (`fmt`, `clippy`, `test`) + angka benchmark nyata (waktu render per monster, ukuran PNG vs WebP lossless, durasi batch 20 monster)

- [ ] **Step 1: Jalankan pemeriksaan kualitas penuh**
  Run: `cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace`
  Expected: seluruh perintah keluar dengan exit code 0 tanpa warning.

- [ ] **Step 2: Build release dan jalankan benchmark pada 4 arketipe contoh + batch 20 variasi**
  Run: `cargo build --release`
  Jalankan `target/release/pixelsprite.exe render` untuk keempat file di `examples/monsters/` ke folder sementara `output/bench_single/`, serta jalankan `batch` 20 variasi (memakai `--vary-seed`). Catat dari `validation.json` dan `batch_report.json`: waktu render per monster (ms), ukuran `atlas.png` (byte), ukuran `atlas.webp` (byte), rasio WebP/PNG, dan jumlah warna palet.

- [ ] **Step 3: Tulis `README.md` ringkas**
  Sertakan perintah build, contoh CLI (`render`, `batch`, `validate`, `schema`), struktur output, dan tabel hasil benchmark aktual (jangan memakai angka klaim eksternal).

- [ ] **Step 4: Commit**
  Run: `git add README.md && git commit -m "docs: add usage guide and measured release benchmarks"`
