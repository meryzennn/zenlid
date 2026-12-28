# Instruksi pengerjaan Zenlid

Berlaku di seluruh repo. Gunakan [PRD](PRD-Zenlid.md) untuk tujuan dan aturan produk, [roadmap](docs/ROADMAP.md) untuk batas versi dan [temuan](docs/temuan.md) untuk bukti. Spesifikasi teknis menjelaskan penerapan. Jika ada pertentangan penting, ungkapkan dan selesaikan dengan pemilik sebelum menerapkan bagian tersebut.

## Sebelum mengubah kode

- Pada setiap prompt dan sesi Zenlid, jalankan perintah terminal lewat RTK untuk menghemat token. Gunakan `rtk <perintah>` jika didukung, atau `rtk proxy <perintah>` untuk perintah lain dan keluaran yang harus utuh. Alat baca, edit dan navigasi kode bawaan tetap digunakan langsung.

- Periksa status kerja dan instruksi yang berlaku pada folder sasaran. Pertahankan perubahan pengguna.
- Pemilik membuka pengembangan seluruh v0.1 (A1–A7) sambil [pembuktian Fase 0](docs/FASE-0.md) berjalan. Ini bukan kelulusan Fase 0, izin rilis, atau izin memulai v0.5.
- Untuk permintaan melanjutkan pengembangan, kerjakan tugas siap berikutnya di [roadmap](docs/ROADMAP.md) tanpa meminta konfirmasi per patch. Jika satu tugas terhambat, lanjutkan bagian independen. Satukan bukti yang menunggu pemilik dalam [checklist](docs/temuan.md#checklist-menunggu-pemilik). Hormati permintaan yang lingkupnya lebih sempit atau dihentikan.
- Baca bagian terkait saja. Keputusan berlabel **usulan** harus tetap dapat ditinjau. Jangan mengubah default produk yang belum disetujui secara diam-diam.
- Gunakan Rust stable MSVC x64. Teks UI, identifier, dan komentar kode menggunakan bahasa Inggris. Dokumentasi proyek memakai bahasa Indonesia.

## Batas perubahan

- Tulis kode, desain ikon dan aset dari nol. Jangan memindahkan kode, konfigurasi, shader, ikon atau aset proyek referensi.
- Dependensi langsung yang diizinkan adalah `windows`, `serde`, `serde_json` dengan `preserve_order`, dan satu klien HTTPS ringan tanpa runtime async saat fitur memerlukannya. Fase 0 tidak perlu klien HTTP. Minta persetujuan untuk tambahan di luar PRD atau lingkup tugas.
- `zenlid-core` harus bisa diuji tanpa Windows. Masukkan waktu sebagai parameter. Tempatkan FFI di batas platform, batasi `unsafe` dan jelaskan invariant setiap blok dengan komentar `SAFETY`.
- Jaga thread UI bebas dari I/O yang memblokir. Saat diam tidak ada perulangan gambar aktif.

## Data dan pengujian

Gunakan profil uji terisolasi melalui `CLAUDE_CONFIG_DIR`. Jangan mengubah konfigurasi Claude asli. Jangan mengakses kredensial atau menyimpan payload mentah. Gunakan fixture sintetis sampai data yang sudah disamarkan dapat ditinjau. Tidak ada keputusan izin lewat notch pada Fase 0 atau v0.1. Jangan menjalankan probe nyata di CI.

Setelah workspace tersedia, jalankan pemeriksaan yang sesuai di root repo.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --release --target x86_64-pc-windows-msvc
```

Di host non-Windows jalankan tes core jika memungkinkan. Nyatakan secara spesifik bagian yang belum diuji. Jangan menandai hasil manual dari simulasi atau kompilasi.

## Saat menyerahkan perubahan

Laporkan ID tugas, file yang berubah, perilaku baru, perintah beserta hasilnya, dan risiko tersisa. Tambahkan bukti uji yang sudah disamarkan ke [temuan](docs/temuan.md). Jangan menulis hasil hipotesis sebagai pengukuran. Hindari rilis, push atau perubahan pengaturan pengguna yang tidak diminta.

## Batas riset 1.6

Tinjau [agen](docs/RISET-AGEN.md), [animasi](docs/ANIMASI-KARTU.md) dan [media](docs/MUSIK-DAN-LIRIK.md) sebelum menilai perubahan lingkup. Permintaan riset tidak memberi izin untuk memasang hook, mengubah konfigurasi, menjalankan CLI akun, mengambil lirik atau membuat implementasi. Ketika implementasi diminta kelak, gunakan profil uji per host dan kontrak output pasif masing-masing. Jangan mengaktifkan integrasi melalui migrasi.

## Acuan desain

[DESIGN.md](DESIGN.md) dan [token](design/tokens.json) mendefinisikan tampilan. Prototipe HTML hanya untuk review. Pertahankan renderer native. Bedakan anggaran awal B01–B03 dari sasaran optimasi O01–O06 di [protokol pengukuran](docs/PERFORMA.md).
