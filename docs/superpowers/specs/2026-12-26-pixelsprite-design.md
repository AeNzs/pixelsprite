# Desain Teknis: `pixelsprite` — Generator Aset Monster Pixel dari Blueprint 3D

**Status:** Draft untuk review  
**Tanggal:** 2026-12-26  
**Platform awal:** Windows desktop, pemrosesan lokal & headless  
**Teknologi utama:** Pure-Rust (CPU software rasterizer)  
**Output:** Spritesheet WebP lossless + PNG transparan, palet, metadata JSON, laporan validasi, dan `preview.html`

---

## 1. Konteks, Tujuan, dan Alasan (Intent & Why)

Dokumen ini menyelaraskan rancangan awal di [plan.md](file:///c:/Users/User/OneDrive/Desktop/project/pixelsprite/plan.md) dengan alur kerja pada thread referensi:

- **Pembuat konten (AI atau manusia)** hanya menghasilkan **blueprint model 3D sederhana** berbasis JSON yang ringkas dan hemat token. Dengan cara ini, ratusan spesies monster berbeda dapat dibuat tanpa membebani konteks/token dan tanpa terkunci pada satu template berkaki dua.
- **Pipeline lokal Rust** memproses seluruh tahap sisanya secara otomatis, cepat, dan deterministik: procedural 3D modeling, auto-rigging & animasi, rasterisasi 3D ke pixel art 5 arah, selective outline & shading, kuantisasi palet adaptif maksimal 64 warna, serta ekspor WebP lossless + PNG + JSON.

**Lingkungan terverifikasi:** Windows desktop, `rustc 1.98.1`, `cargo 1.98.1`. Direktori proyek saat ini belum diinisialisasi sebagai repository Git.

> Klaim angka pada thread referensi (77 KB per monster, 286 monster, dan waktu token) dipakai sebagai gambaran bentuk output dan target arsitektur, bukan angka yang dianggap sudah terbukti sebelum diuji lewat benchmark lokal.

---

## 2. Goals, Non-Goals, dan Anti-Goals

### Goals
- Blueprint JSON ramah-AI untuk minimal empat arketipe tubuh: `biped`, `quadruped`, `flying`, dan `blob`.
- Auto-rigging berbasis tag `bone` dengan kalkulasi pivot sendi otomatis dari bounding box part.
- 6 animasi × 5 arah pandang dengan preset default **105 frame** (`idle`: 4, `walk`: 4, `attack`: 4, `hit`: 2, `death`: 4, `special`: 3), jumlah frame dan durasi dapat dikonfigurasi.
- Render CPU **100% deterministik bit-for-bit** pada resolusi `32×32`, `64×64` (default), dan `128×128`, tanpa ketergantungan GPU atau window.
- 3-tier quantized toon shading per kelompok material dan selective 1px outline berbasis siluet serta diskontinuitas depth/normal.
- Palet adaptif global maksimal **63 warna opak + 1 entri transparan** yang dikunci lintas seluruh frame satu monster.
- Ekspor atomik menghasilkan `config.json`, `atlas.png`, `atlas.webp` (lossless), `metadata.json`, `palette.png`, `validation.json`, dan `preview.html`.
- Pemrosesan batch paralel (`rayon`) dengan isolasi kegagalan per monster, laporan progres, pembatalan, `--resume` berbasis hash konfigurasi + versi generator, dan galeri `index.html`.

### Non-Goals (MVP)
- Impor mesh bebas tanpa rig dengan deteksi kerangka otomatis berbasis ML.
- Shader PBR fotorealistik atau tekstur beresolusi tinggi.
- Editor 3D visual interaktif penuh.
- Layanan cloud, marketplace, atau integrasi langsung ke satu game engine tertentu.

### Anti-Goals (Gagal secara Produk Meski Berjalan Teknis)
- Framing bergetar, berubah skala, atau auto-zoom antar-frame.
- Anggota tubuh terpotong (clipping) pada pose ekstrem atau salah satu arah pandang.
- Garis outline menutupi/menghitamkan detail kecil seperti mata atau aksesori halus.
- Kedipan warna/palet (flicker) antar-frame saat animasi diputar.
- Format blueprint JSON yang terlalu verbose sehingga boros token untuk AI.

---

## 3. Pendekatan yang Dipertimbangkan (Approaches)

| Pendekatan | Ringkasan | Trade-off | Keputusan |
|---|---|---|---|
| **Opsi A — Pure-Rust CPU Software Rasterizer + JSON Blueprint** | Semua tahap (mesh, rig, animasi, rasterisasi orthographic ke G-buffer, shading, outline, palet, ekspor) berjalan murni di CPU dalam Rust. Preview berupa `preview.html` mandiri. | **Pro:** 100% deterministik lintas mesin, zero GPU/driver drama, headless native, compile cepat, batch ratusan monster cepat & hemat RAM. **Kontra:** Perlu menulis rasterizer & transform/skinning sederhana sendiri (~300–500 baris), tidak cocok untuk shader PBR berat. | **Dipilih** |
| **Opsi B — Rust + `wgpu` Offscreen Renderer** | Blueprint & auto-rig sama, tetapi render memakai `wgpu` + shader WGSL. | **Pro:** Sangat cepat untuk high-poly atau resolusi besar. **Kontra:** Butuh GPU/driver aktif, hasil pixel dapat berbeda antar GPU, dan boilerplate buffer readback berlebihan untuk sprite 64×64. | Ditolak |
| **Opsi C — Rust + Bevy** *(rencana awal `plan.md`)* | Memakai Bevy untuk scene graph, animasi, offscreen render-to-texture, dan desktop preview. | **Pro:** Ekosistem glTF/3D lengkap jika ingin jadi editor visual penuh. **Kontra:** Compile berat, headless offscreen rumit & sensitif driver, overkill untuk CLI batch generator. | Ditolak |

---

## 4. Arsitektur & Modul (Cargo Workspace)

```text
Blueprint JSON (+ opsional seed)
        │
        ▼
[pixelsprite-core]   Validasi schema, batas aman, hash deterministik
        │
        ▼
[pixelsprite-mesh]   Primitif 3D prosedural + mirror_x + normal & material ID
        │
        ▼
[pixelsprite-rig]    Auto-rig per arketipe + pivot sendi + pose(anim, t) stateless
        │
        ▼
[pixelsprite-render] Pass 1: global bbox gabungan (semua animasi & arah)
                     Pass 2: orthographic CPU rasterizer → G-buffer per pixel
        │
        ▼
[pixelsprite-pixel]  3-tier toon shading → selective 1px outline → palet 64 warna
        │
        ▼
[pixelsprite-export] Fixed-cell atlas packer → ekspor atomik PNG/WebP/JSON/HTML
        │
        ▼
[pixelsprite-cli]    render | batch (rayon + resume) | validate | schema
```

| Crate | Tanggung Jawab |
|---|---|
| `pixelsprite-core` | Schema `MonsterSpec` (JSON + `schema_version`), preset render/animasi/arah (di file terpisah/CLI agar `MonsterSpec` tetap ringkas), validasi rentang aman parameter & ID stabil, canonical JSON + hash gabungan (`effective_hash = hash(spec_canonical, preset_canonical, generator_version)`) untuk cache/resume. |
| `pixelsprite-mesh` | Pembangkit primitif 3D prosedural (`sphere`, `ellipsoid`, `box`, `rounded_box`, `cylinder`, `capsule`, `cone`, `torus`, `prism`), ekspansi `mirror_x` (menggandakan sisi kiri/kanan pada sumbu `X`, membalik tanda `pos.x` & rotasi Y/Z terkait, serta menukar tag `*_l` ↔ `*_r`), perhitungan normal, serta penandaan `material_id` dan `part_id` per triangle/vertex. |
| `pixelsprite-rig` | Auto-rigging per arketipe (`biped`, `quadruped`, `flying`, `blob`) berdasarkan tag `bone` (`root`, `torso`, `head`, `arm_l`, `arm_r`, `leg_l`, `leg_r`, `wing_l`, `wing_r`, `tail`, `eye`, `horn`, `weapon`). Menghitung pivot sendi otomatis dari bounding box part (atau override opsional di spec). Menyediakan evaluator pose **stateless** `pose(archetype, anim, normalized_t)` yang tidak bergantung pada frame sebelumnya dan tidak menduplikasi frame awal di akhir loop. |
| `pixelsprite-render` | Rasterizer orthographic CPU berbasis triangle rasterization dengan Z-buffer. Menghasilkan G-buffer per pixel (`color_base`, `depth`, `normal`, `material_id`, `part_id`, `alpha`). Melakukan **pass 1** untuk menghitung *global bounding box* gabungan seluruh pose animasi dan seluruh arah pandang sehingga skala proyeksi tetap tunggal di semua frame. Pivot tanah `(0, 0, 0)` dikunci ke titik tengah-bawah sel (`x = floor(w / 2)`, `y = h - margin_bottom`, default `margin_bottom = 2` px pada `64×64`), sementara arketipe `flying` mengambang di atas origin tersebut melalui offset vertikal animasi. Jika pose lebar (mis. `death` atau ayunan senjata) membuat tinggi `idle` menyusut di bawah 45% tinggi sel, `validation.json` mencatat peringatan framing. |
| `pixelsprite-pixel` | Pipeline pasca-proses pixel art: (1) 3-tier quantized toon shading per kelompok material dengan **key light terikat kamera** (arah atas-kiri layar konsisten di semua arah pandang + ambient fill, tanpa dithering/blur/AA temporal); (2) selective 1px outline dari siluet + ambang diskontinuitas depth/normal, menghormati flag per-part (`outline: "full" | "silhouette_only" | "none"`) agar mata/detail kecil tidak tertutup garis; default warna outline memakai *tinted dark* per kelompok material (digelapkan & sedikit digeser hue-nya), dengan opsi preset *single dark ink* satu warna global; (3) **global adaptive palette** lintas seluruh frame satu monster (maks 63 warna opak + 1 entri transparan; warna outline ikut dihitung; alpha biner default): jika total warna unik sudah ≤ 63, warna hasil 3-tier shading dipertahankan persis tanpa penggabungan; kuantisasi adaptif deterministik aktif otomatis saat total warna unik > 63. |
| `pixelsprite-export` | Fixed-cell atlas packer (tanpa trim per frame; otomatis membagi ke beberapa halaman bila melebihi batas ukuran atlas), ekspor atomik (tulis ke direktori sementara di target yang sama lalu rename), menghasilkan `config.json`, `atlas.png`, `atlas.webp` (lossless), `metadata.json`, `palette.png`, `validation.json`, dan `preview.html` (player sprite mandiri nearest-neighbor `1x–8x` dengan kontrol animasi, arah, dan play/pause/step). |
| `pixelsprite-cli` | Entry point CLI dengan subcommand: `render`, `batch` (paralel via `rayon`, isolasi error per monster, progres, penanganan Ctrl+C/cancel, `--resume` berbasis `effective_hash`, serta `index.html` galeri batch), `validate`, dan `schema` (mencetak JSON Schema + contoh blueprint ringkas untuk prompt AI). |

**Aturan desain lintas modul:**
- Tidak ada efek temporal acak per frame (motion blur, TAA, noise per-frame).
- Animasi berjalan dibuat *in-place*; perpindahan karakter di dunia game ditangani engine game.
- Geometri kaku mengikuti tulang (rigid part attachment) dipakai sebagai default MVP; hierarki parent-child tulang memastikan `eye`/`horn` mengikuti `head` dan `weapon` mengikuti tangan/arm.

---

## 5. Kontrak Blueprint JSON, Arah, Animasi, dan Output

### Contoh Blueprint Ringkas (`monster_spec.json`)

Format dirancang padat (~25–35 baris) agar hemat token saat dibuat oleh AI maupun disunting manual:

```json
{
  "schema_version": 1,
  "id": "imp_001",
  "archetype": "biped",
  "seed": 42,
  "palette_groups": {
    "skin": "#8a3b4f",
    "belly": "#d28c7c",
    "horn": "#e5d5b5",
    "eye": "#ffe066"
  },
  "parts": [
    { "id": "body", "shape": "ellipsoid", "bone": "torso", "pos": [0, 0.55, 0], "size": [0.48, 0.52, 0.36], "mat": "skin" },
    { "id": "belly", "shape": "ellipsoid", "bone": "torso", "pos": [0, 0.50, 0.16], "size": [0.30, 0.32, 0.16], "mat": "belly", "outline": "silhouette_only" },
    { "id": "head", "shape": "sphere", "bone": "head", "pos": [0, 0.98, 0.02], "size": [0.42, 0.38, 0.38], "mat": "skin" },
    { "id": "eye", "shape": "sphere", "bone": "eye", "pos": [0.11, 1.02, 0.20], "size": [0.09, 0.10, 0.06], "mat": "eye", "mirror_x": true, "outline": "none" },
    { "id": "horn", "shape": "cone", "bone": "horn", "pos": [0.14, 1.24, 0.0], "rot": [0, 0, -25], "size": [0.10, 0.24, 0.10], "mat": "horn", "mirror_x": true },
    { "id": "arm", "shape": "capsule", "bone": "arm_l", "pos": [0.34, 0.62, 0], "size": [0.14, 0.34, 0.14], "mat": "skin", "mirror_x": true },
    { "id": "leg", "shape": "capsule", "bone": "leg_l", "pos": [0.16, 0.22, 0], "size": [0.16, 0.32, 0.16], "mat": "skin", "mirror_x": true }
  ]
}
```

> **Keputusan desain terkait `seed` & preset render:**
> - **`seed`** bersifat opsional (default `0`) dan pada render default **tidak mengubah proporsi/warna blueprint manual** — hanya dicatat di metadata untuk identitas aset dan baru dipakai saat flag variasi batch eksplisit diaktifkan (`--vary-seed`, mis. pergeseran hue/value kecil yang deterministik).
> - **Preset render** (resolusi `32`/`64`/`128`, elevasi kamera, mode `5` atau `8` arah, mode warna outline, jumlah frame & durasi animasi) diletakkan di **CLI / file `render_preset.json` terpisah**, bukan di dalam `MonsterSpec`, agar blueprint AI tetap ringkas dan hemat token.

### Aturan Konvensi Koordinat, Arah, dan Animasi
- **Sistem koordinat model (right-handed):** `+Y` ke atas, `+Z` ke depan (menghadap kamera pada `front`), `+X` ke kiri karakter (sisi kanan layar pada tampak depan), dengan tanah di `Y = 0`. Sisi kiri karakter (`arm_l`, `leg_l`) berada di `pos.x > 0`; `mirror_x: true` otomatis membentuk pasangannya (`arm_r`, `leg_r`) di `-pos.x`.
- **5 arah pandang default (kamera mengorbit CCW dilihat dari atas `+Y`):**
  - `front`: `0°` (dari `+Z`)
  - `front_diag`: `45°` (depan + sisi kiri karakter `+X`)
  - `side`: `90°` (sisi kiri karakter `+X`)
  - `back_diag`: `135°` (belakang + sisi kiri karakter `+X`)
  - `back`: `180°` (dari `-Z`)
  - Model asimetris dirender dari arah aslinya tanpa pencerminan otomatis. Tersedia preset opsional **`--directions 8`** (menambah `225°`, `270°`, `315°`) untuk monster asimetris yang tidak boleh dicerminkan oleh game engine.
  - Elevasi kamera orthographic tetap per preset (default `20°` untuk rasa 2.5D/isometrik ringan).
- **6 animasi default (total 21 frame × 5 arah = 105 frame):**

| Animasi | Frame/Arah | Durasi Default/Frame (ms) | Loop |
|---|---:|---:|---|
| `idle` | 4 | 200 | Ya |
| `walk` | 4 | 130 | Ya |
| `attack` | 4 | 100 | Tidak |
| `hit` | 2 | 120 | Tidak |
| `death` | 4 | 160 | Tidak |
| `special` | 3 | 140 | Tidak |

- **Hierarki tulang standar:**
  - `biped` / `flying`: `root → torso → head → {eye, horn}`, `torso → {arm_l, arm_r, wing_l, wing_r, leg_l, leg_r, tail, weapon}`.
  - `quadruped`: `root → torso → {head, leg_l, leg_r, tail}` (kaki depan/belakang dibedakan otomatis lewat posisi Z relatif terhadap pusat torso).
  - `blob`: `root → torso → {head, eye, horn, arm_l, arm_r}` dengan squash-and-stretch volume-preserving.
  - Part `weapon` menempel pada `arm_r` bila ada, atau jatuh balik ke `torso`.

### Struktur Output per Monster

```text
output/<monster_id>/
├── config.json       # Spesifikasi canonical + preset render efektif
├── atlas.png         # Format kompatibilitas utama (RGBA, binary alpha default)
├── atlas.webp        # Lossless WebP (diukur aktual terhadap PNG)
├── metadata.json     # Metadata netral engine
├── palette.png       # Strip palet terurut (maks 64 entri termasuk transparan)
├── validation.json   # Laporan cek otomatis & statistik ukuran/waktu
└── preview.html      # Player sprite mandiri (nearest-neighbor 1x–8x)
```

Pada mode `batch`, direktori output root juga menghasilkan `batch_report.json` (status tiap aset, durasi, error jika gagal, hash cache) dan `index.html` (galeri semua monster).

### Field Minimal `metadata.json`
- `schema_version`, `generator_version`, `asset_id`, `seed`, `spec_hash`, `effective_hash`
- `sprite_size` (`{ w, h }`), `atlas_pages` (daftar halaman jika multi-page beserta `{ page, w, h, png, webp }`)
- `palette` (`{ max_colors, actual_colors, transparent_index, file }`)
- `camera` (`{ projection: "orthographic", elevation_deg }`)
- `directions` (array `{ name, yaw_deg }`)
- `animations` (map/array `{ name, loop, frame_durations_ms, frame_count }`)
- `frames` (daftar entry `{ animation, direction, frame_index, page, rect: { x, y, w, h }, pivot: { x, y } }` dengan origin kiri atas dalam satuan pixel)

---

## 6. Kriteria Penerimaan & Tahapan Implementasi

### Kriteria Penerimaan
1. **Validitas frame:** Preset default menghasilkan **105 frame valid** (6 animasi, 5 arah) dengan dimensi tepat (`32×32`, `64×64`, atau `128×128`).
2. **Palet:** Total warna unik termasuk transparansi ≤ 64; warna outline tercakup dalam palet yang sama untuk seluruh frame monster.
3. **Framing & pivot:** Tidak ada frame kosong, tidak ada anggota tubuh terpotong di batas sel, skala tetap di seluruh pose/arah, dan pivot tanah konsisten.
4. **Loop bersih:** Animasi loop (`idle`, `walk`) tidak memiliki duplikasi frame awal di akhir urutan; akses frame ke-`k` independen dari urutan render.
5. **Keterbacaan visual:** Siluet, mata, anggota tubuh utama, dan pembeda pose terbaca jelas pada ukuran `64×64` dan pembesaran `4x` nearest-neighbor di `preview.html` tanpa kedipan warna/outline yang mengganggu.
6. **Paritas format:** Dekode `atlas.png` dan `atlas.webp` lossless menghasilkan pixel identik setelah RGB pada pixel transparan (`alpha = 0`) dinormalisasi ke `(0, 0, 0)`.
7. **Determinisme:** Menjalankan ulang `render` dengan spec, seed, dan versi generator yang sama menghasilkan hash byte/pixel yang sama persis.
8. **Ketahanan batch:** Batch 20+ monster dengan 1 konfigurasi sengaja rusak tetap menyelesaikan seluruh aset valid, melaporkan kegagalan aset rusak tanpa membatalkan batch, menghasilkan penulisan atomik, dan `--resume` melewati aset yang hash-nya sudah cocok.

### Tahapan Implementasi
- **Tahap A — Core + Mesh + Rasterizer Dasar:** Workspace Cargo, `pixelsprite-core`, `pixelsprite-mesh`, dan rasterizer orthographic CPU yang merender 1 objek primitif menjadi PNG transparan `64×64`.
- **Tahap B — Gaya Pixel Art:** 3-tier toon shading, selective 1px outline dengan flag per-part, dan kuantisasi palet adaptif global ≤ 64 warna.
- **Tahap C — Auto-Rig + 6 Animasi + 5 Arah:** Kalkulasi pivot sendi otomatis, pose stateless 6 animasi, pass global bounding box 5 arah tanpa clipping.
- **Tahap D — Exporter + Validator + Preview:** Fixed-cell atlas packer (mendukung multi-page), ekspor atomik PNG + WebP lossless + `metadata.json` + `palette.png` + `validation.json` + `preview.html`.
- **Tahap E — Multi-Arketipe + Batch Runner + Schema CLI:** Dukungan penuh 4 arketipe (`biped`, `quadruped`, `flying`, `blob`), `batch` paralel `rayon` dengan resume & galeri `index.html`, serta subcommand `schema`.
- **Tahap F — Benchmark & Evaluasi:** Pengukuran waktu render per monster, penggunaan RAM puncak pada batch besar, perbandingan ukuran file PNG vs WebP lossless, dan tinjauan keterbacaan visual.

---

## 7. Keputusan Teknis yang Diserahkan ke Builder (Left to the Builder)

- Pemilihan crate spesifik untuk serialisasi (`serde`, `serde_json`), CLI (`clap`), paralelisme (`rayon`), hashing (`sha2` atau `blake3`), error handling (`thiserror`/`anyhow`), dan encoding gambar (`image` / `webp` lossless — wajib lolos uji paritas pixel PNG vs WebP).
- Algoritma kuantisasi palet adaptif deterministik (mis. median-cut / Octree / k-means dengan tie-breaking deterministik dan penguncian warna outline).
- Struktur internal modul/struct di dalam tiap crate dan tessellation segment default tiap primitif 3D (selama bentuk terbaca pada `32–128` px dan cepat dirasterisasi).
- Detail kurva easing dan amplitudo rotasi/translasi spesifik tiap animasi untuk tiap arketipe selama jelas secara visual, bebas clipping, dan deterministik.
- Batas maksimal ukuran satu halaman atlas (mis. `2048×2048` px) sebelum pagination aktif.
