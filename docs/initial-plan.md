\# Rancangan dan Requirement: Generator Aset Monster Pixel dari 3D



\*\*Status:\*\* rancangan awal MVP  

\*\*Platform awal:\*\* Windows desktop, proses lokal  

\*\*Teknologi utama:\*\* Rust + Bevy  

\*\*Output:\*\* spritesheet PNG/WebP transparan dan metadata JSON



\## 1. Tujuan produk



Membangun tool yang menghasilkan aset monster pixel untuk game 2D dari model 3D sederhana.



Pengguna dapat memilih bentuk monster, mengubah proporsinya, memilih animasi dan arah pandang, lalu mengekspor spritesheet. Proses berulang dapat dijalankan secara batch menggunakan konfigurasi dan seed.



Referensi postingan digunakan sebagai gambaran fitur. Klaim ukuran 77 KB, jumlah 286 monster, dan waktu pengerjaannya tidak dijadikan target yang sudah terbukti.



\## 2. Ruang lingkup



| Tahap | Cakupan |

|---|---|

| \*\*MVP\*\* | Satu template monster berkaki dua; variasi bentuk dan warna; animasi idle/walk; lima arah; pixelisasi; ekspor |

| \*\*Versi berikutnya\*\* | Template berkaki empat dan melayang; enam animasi; impor GLB yang sudah memiliki rig; batch besar |

| \*\*Pengembangan lanjutan\*\* | Rigging untuk model eksternal, editor visual lengkap, integrasi engine game |



\*\*Tidak termasuk MVP:\*\* pembuatan mesh dari prompt, auto-rig untuk sembarang anatomi, marketplace, dan layanan cloud.



“Rigging otomatis” pada MVP berarti memasang kerangka yang telah dirancang untuk template tubuh tersebut. Sistem tidak perlu menebak kerangka model bebas.



\## 3. Alur pengguna



1\. Pilih template monster.

2\. Atur bentuk tubuh, anggota tubuh, aksesori, warna, dan seed.

3\. Lihat model 3D dan preview pixel.

4\. Pilih animasi, arah pandang, ukuran sprite, serta palet.

5\. Periksa animasi pada ukuran asli dan pembesaran nearest-neighbor.

6\. Ekspor spritesheet dan metadata.

7\. Simpan konfigurasi untuk menghasilkan ulang aset yang sama.



Batch memakai konfigurasi yang sama dengan daftar seed atau variasi parameter.



\## 4. Arsitektur



```text

Konfigurasi + seed

&#x20;       ↓

Generator model dan material

&#x20;       ↓

Template kerangka + pose animasi

&#x20;       ↓

Render frame 3D ke tekstur

&#x20;       ↓

Pixelisasi, shading, dan outline

&#x20;       ↓

Palet bersama untuk seluruh animasi

&#x20;       ↓

Penyusunan spritesheet

&#x20;       ↓

PNG / WebP + JSON + laporan validasi

```



| Modul | Tanggung jawab |

|---|---|

| `asset\_core` | Konfigurasi, seed, identitas aset, validasi parameter |

| `model\_generator` | Membuat geometri dan variasi bentuk monster |

| `rig\_animation` | Kerangka template, pose, dan sampling animasi |

| `renderer` | Kamera, pencahayaan, render warna, depth, dan normal |

| `pixel\_processor` | Transparansi, shading, outline, pembatasan warna |

| `sprite\_export` | Atlas, metadata, PNG dan WebP |

| `batch\_runner` | Antrean, progres, pembatalan, dan melanjutkan pekerjaan |

| `preview` | Tampilan 3D, pixel, dan pemutaran animasi |



CLI dibangun lebih dahulu agar pipeline dapat diuji tanpa bergantung pada editor. Preview desktop memakai pipeline yang sama dengan ekspor.



Bevy menyediakan contoh pemuatan scene glTF, animasi, dan render ke tekstur yang dapat dijadikan dasar implementasi. \[Sumber: contoh resmi Bevy](https://bevy.org/examples/).



\## 5. Requirement fungsional



| ID | Requirement | Prioritas |

|---|---|---|

| FR-01 | Membuat monster dari satu template berkaki dua | MVP |

| FR-02 | Mengatur proporsi kepala, badan, tangan, kaki, mata, dan tanduk dalam rentang aman | MVP |

| FR-03 | Menyimpan dan memuat konfigurasi beserta seed | MVP |

| FR-04 | Memasang kerangka template dan menjalankan idle/walk | MVP |

| FR-05 | Merender lima arah dengan framing dan skala konsisten | MVP |

| FR-06 | Menghasilkan sprite 32×32, 64×64, atau 128×128 | MVP |

| FR-07 | Membuat outline selektif dan shading bertingkat | MVP |

| FR-08 | Menggunakan satu palet untuk seluruh frame satu monster | MVP |

| FR-09 | Mengekspor PNG, WebP lossless, dan JSON | MVP |

| FR-10 | Menampilkan preview animasi, arah, dan pembesaran pixel | MVP |

| FR-11 | Memproses batch, melaporkan kegagalan per aset, dan mendukung pembatalan | MVP |

| FR-12 | Menambah attack, hit, death, dan satu animasi khusus | Berikutnya |

| FR-13 | Mengimpor GLB dengan rig dan animasi yang kompatibel | Berikutnya |



\## 6. Aturan model dan animasi



\### Model



\- Detail harus terbaca pada ukuran sprite sebenarnya.

\- Parameter memiliki batas agar anggota tubuh tidak terlepas atau bertabrakan secara ekstrem.

\- Geometri, material, dan aksesori menggunakan ID stabil.

\- MVP memakai bagian tubuh kaku yang mengikuti tulang; deformasi kulit halus ditambahkan bila dibutuhkan.

\- Model asimetris dirender dari arah sebenarnya, tanpa pencerminan otomatis.



\### Animasi



Default MVP:



| Animasi | Frame per arah | Pemutaran |

|---|---:|---|

| Idle | 8 | Loop |

| Walk | 8 | Loop |



Lima arah menghasilkan \*\*2 × 8 × 5 = 80 frame\*\* per monster.



Pose dihitung langsung dari waktu animasi. Mengakses frame ke-6 tidak boleh bergantung pada apakah frame sebelumnya sudah dirender.



Frame loop tidak menyertakan duplikasi frame awal pada akhir urutan. Animasi berjalan dibuat \*in-place\*; perpindahan karakter di dunia game ditangani oleh game.



\### Arah pandang



Default lima tampilan: depan, depan-serong, samping, belakang-serong, dan belakang.



Konfigurasi menyimpan sudut yaw numerik beserta nama arah. Lima tampilan ini tidak otomatis berarti dukungan gerak penuh delapan arah. Ekspor delapan arah dapat ditambahkan, dengan pencerminan hanya untuk aset yang sesuai.



\## 7. Requirement visual pixel art



| Aspek | Aturan |

|---|---|

| Kamera | Orthographic, dengan elevasi tetap per preset |

| Framing | Memakai batas gabungan seluruh pose dan arah; tidak auto-zoom per frame |

| Pivot | Titik acuan kaki/tanah tetap pada seluruh frame |

| Latar | Transparan |

| Alpha | Default biner: transparan atau opak |

| Palet | Maksimal 63 warna opak + 1 entri transparan |

| Shading | Default tiga tingkat terang untuk setiap kelompok material |

| Outline | Tebal satu pixel pada resolusi akhir |

| Pembesaran | Nearest-neighbor |

| Dithering | Mati secara default |

| Efek temporal | Motion blur, temporal AA, dan efek acak per frame dimatikan |



\*\*Outline selektif\*\* dibuat dari siluet serta perbedaan depth/normal yang melewati ambang. Garis interior yang menutupi detail kecil harus dapat dinonaktifkan atau dikurangi.



Palet dihitung dari sampel seluruh animasi dan arah, kemudian dikunci sebelum pemrosesan final. Warna outline ikut dihitung dalam batas palet.



Hasil render kecil tetap membutuhkan penilaian visual. Pembatasan warna dan outline otomatis tidak menjamin semua bentuk langsung terlihat seperti pixel art yang digambar manual.



\## 8. Kontrak output



```text

monster\_0001/

├── config.json

├── atlas.png

├── atlas.webp

├── metadata.json

├── palette.png

└── validation.json

```



PNG menjadi format kompatibilitas utama. WebP lossless disediakan sebagai alternatif distribusi; dukungan impor perlu diperiksa pada engine tujuan.



Metadata minimal memuat:



\- Versi schema dan generator.

\- ID aset serta seed.

\- Ukuran atlas dan frame.

\- Nama animasi, durasi tiap frame, dan status loop.

\- Nama arah dan sudut kamera.

\- Rectangle setiap frame di atlas.

\- Pivot dalam koordinat pixel, dengan origin kiri atas.

\- Referensi palet dan file gambar.



MVP memakai sel berukuran tetap dan tidak memangkas frame secara individual. Jika atlas melebihi batas yang ditetapkan, exporter membaginya menjadi beberapa halaman dan mencatat nomor halaman pada metadata.



Encoder `image` mendukung WebP lossless. Ukuran file harus diukur pada aset aktual; WebP tidak ditetapkan selalu lebih kecil daripada PNG. \[Sumber: dokumentasi WebPEncoder](https://docs.rs/image/latest/image/codecs/webp/struct.WebPEncoder.html).



\## 9. Requirement nonfungsional



| ID | Requirement |

|---|---|

| NFR-01 | Setelah dependensi tersedia, generasi dan ekspor dapat berjalan tanpa internet |

| NFR-02 | Konfigurasi, seed, versi tool, dan lingkungan render yang sama menghasilkan keluaran pixel yang sama |

| NFR-03 | Kesamaan pixel lintas GPU/driver tidak dijanjikan; perbedaannya harus diuji |

| NFR-04 | Penggunaan memori dibatasi melalui pemrosesan bertahap, bukan memuat semua monster sekaligus |

| NFR-05 | Kegagalan satu aset tidak menggagalkan seluruh batch |

| NFR-06 | Output ditulis secara atomik; file setengah jadi tidak ditandai selesai |

| NFR-07 | Melanjutkan batch hanya memakai cache yang cocok dengan konfigurasi dan versi generator |

| NFR-08 | Log mencatat durasi setiap tahap, jumlah frame, ukuran output, dan pesan kegagalan |

| NFR-09 | Dependensi dikunci setelah uji kompatibilitas; konfigurasi memakai versi schema |

| NFR-10 | Aset sumber pengguna tidak ditimpa ketika ekspor |



Kebutuhan GPU dan backend Windows ditetapkan setelah percobaan renderer. Tidak ada target waktu render atau RAM minimum yang dianggap terverifikasi sebelum benchmark pada perangkat sasaran.



\## 10. Kriteria penerimaan MVP



MVP dinyatakan selesai jika:



1\. Satu konfigurasi menghasilkan \*\*80 frame valid\*\*: dua animasi, delapan frame, lima arah.

2\. Seluruh frame memakai ukuran yang dipilih dan palet maksimal 64 entri termasuk transparansi.

3\. Tidak ada anggota tubuh terpotong, frame kosong, atau perubahan skala antar-frame.

4\. Titik tanah tetap; gerakan naik-turun tubuh berasal dari animasi, bukan perubahan framing.

5\. Idle dan walk dapat diputar berulang tanpa jeda akibat frame duplikat.

6\. Siluet, mata, kaki, dan gerakan utama terbaca pada ukuran 64×64.

7\. Tidak terlihat kedipan warna atau outline yang mengganggu saat preview pada kecepatan normal.

8\. PNG dan WebP yang didekode menghasilkan pixel yang sama setelah RGB pixel transparan dinormalisasi.

9\. Metadata dapat dipakai pemutar sprite sederhana untuk memilih arah dan animasi dengan benar.

10\. Batch 20 variasi selesai tanpa pertumbuhan memori yang terus berlanjut; satu konfigurasi sengaja rusak dilaporkan tanpa menghentikan aset lain.

11\. Pengulangan pada lingkungan render yang sama lolos pemeriksaan konsistensi pixel.



Pemeriksaan otomatis menangani dimensi, warna, alpha, metadata, dan konsistensi. Keterbacaan bentuk serta kelancaran gerakan tetap diperiksa secara visual.



\## 11. Tahapan implementasi



| Tahap | Hasil yang harus tersedia |

|---|---|

| \*\*A — Uji renderer\*\* | Satu objek 3D menjadi PNG transparan 64×64; ekspor tanpa jendela diuji |

| \*\*B — Uji gaya\*\* | Satu monster, satu arah, palet dan outline yang disepakati |

| \*\*C — Animasi\*\* | Idle/walk dengan sampling frame dan pivot konsisten |

| \*\*D — Multi-arah\*\* | Lima arah tanpa clipping atau perubahan skala |

| \*\*E — Exporter\*\* | Atlas PNG/WebP, metadata, dan validator |

| \*\*F — Batch \& preview\*\* | 20 variasi, progres, pembatalan, resume, dan pemutar sprite |

| \*\*G — Evaluasi\*\* | Pengukuran kecepatan, memori, ukuran file, dan kualitas visual |



Tahap berikutnya dimulai setelah hasil tahap sebelumnya lolos pemeriksaan. Penambahan banyak template dilakukan setelah pipeline satu monster bekerja dengan baik.



\## 12. Keputusan awal



\- Gunakan \*\*Rust + Bevy\*\* sebagai implementasi utama.

\- Bangun \*\*CLI dan preview sederhana\*\* sebelum editor lengkap.

\- Mulai dari \*\*satu template berkaki dua\*\*.

\- Gunakan \*\*64×64, lima arah, idle/walk, dan palet maksimal 64 entri\*\* sebagai preset pertama.

\- Sediakan \*\*PNG sebagai output utama\*\*, WebP lossless sebagai alternatif.

\- Tentukan gaya visual melalui satu monster contoh sebelum mengembangkan batch besar.

\- Pilih adapter engine game setelah engine tujuan ditentukan; metadata awal tetap netral.

