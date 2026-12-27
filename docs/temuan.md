# Temuan pengujian Zenlid

[Prosedur Fase 0](FASE-0.md) · [Matriks pengujian](PENGUJIAN.md)

**27 Desember 2026 · Pemeriksaan lokal P0-01 lulus di Windows.** CI GitHub masih tertunda. Tanda — berarti belum ada pengukuran. Referensi teknis tidak dianggap bukti eksekusi.

## Ringkasan Fase 0

| Tugas | Bukti yang diperlukan | Status | Referensi hasil |
| --- | --- | --- | --- |
| P0-01 | Workspace, format, Clippy, tes, release dan CI Windows | Lulus lokal, CI tertunda | [Hasil P0-01](#p0-01--workspace-dan-ci-windows) |
| P0-02 | Meter, kecocokan host, biaya, waktu dan memori CLI | Belum diuji | — |
| P0-03 | Hook CLI dan Desktop, sumber sesi, privasi serta sampel JSONL | Belum diuji | — |
| P0-04 | Tiga keadaan, klik tembus, fokus dan DPI | Belum diuji | — |
| P0-05 | Spring, perubahan target, 165 Hz dan status diam | Belum diuji | — |
| P0-06 | Private working set, CPU dan ukuran binary | Belum diuji | — |

## P0-01 · Workspace dan CI Windows

**Run P0-01-local, 27 Desember 2026 (UTC+7).** Windows 11 23H2 x64, build 22631.4169. Rust dan Cargo 1.101.0 (`stable-x86_64-pc-windows-msvc`), toolset MSVC 14.51.36231, Windows SDK 10.0.28000.0, Git 2.45.2.windows.1. Folder sumber belum memiliki metadata Git sehingga run ini tidak memiliki ID commit. Rust dipasang di direktori temporer `%TEMP%\zenlid-p0-01-rust`, dengan `CARGO_HOME`, `RUSTUP_HOME` dan `PATH` diatur per proses.

| Pemeriksaan | Hasil |
| --- | --- |
| `cargo generate-lockfile --offline` | Lulus. Lockfile berisi tiga crate lokal |
| `cargo fmt --all -- --check` | Lulus |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lulus tanpa peringatan |
| `cargo test --workspace` | Lulus. Dua tes startup menjalankan kedua executable, memeriksa exit sukses dan stdout/stderr kosong |
| `cargo build --workspace --release --target x86_64-pc-windows-msvc` | Lulus. Kedua executable rilis juga dijalankan dengan stdin tertutup dan keluar dengan kode 0 tanpa keluaran |
| `cargo check --locked -p zenlid-core --target x86_64-unknown-linux-gnu` | Lulus dari Windows. Ini pemeriksaan kompilasi, tanpa eksekusi tes Linux |
| Workflow GitHub Actions | YAML dan langkah pemeriksaan, termasuk opsi `--locked`, diverifikasi secara lokal. Eksekusi pada runner GitHub tertunda |

| File di `target/x86_64-pc-windows-msvc/release/` | Format dan subsistem | Ukuran |
| --- | --- | ---: |
| `zenlid.exe` | PE x64, Windows GUI | 105.984 byte |
| `zenlid-hook.exe` | PE x64, Windows Console | 105.472 byte |

Workspace virtual memakai edisi Rust 2024 dan profil rilis sesuai PRD bagian 12. Core adalah library portabel yang melarang `unsafe`. Clippy mewajibkan dokumentasi blok `unsafe` di seluruh workspace. Kedua titik masuk langsung selesai. Tabel dependensi workspace siap menampung dependensi yang dipakai bersama ketika diperlukan. P0-01 memakai pustaka standar saja. Workflow memakai checkout yang dikunci ke SHA dan akses `contents: read` untuk menjalankan pemeriksaan saat push atau pull request.

**Konteks untuk pekerjaan berikutnya.** Mulai dari [P0-01 di panduan Fase 0](FASE-0.md#p0-01--workspace-dan-pemeriksaan-awal) dan [workflow](../.github/workflows/ci.yml). Catat tautan run Windows pertama di sini ketika repo GitHub tersedia. Setelah kriteria P0-01 terpenuhi dan pemilik memberi izin, tugas berikutnya adalah P0-02. Belum ada probe akun, pemasangan hook, adapter, UI, atau pengukuran performa. Ukuran di atas hanya ukuran executable titik masuk minimal. Bukti RAM, CPU, fokus, DPI, klik tembus dan kelancaran 165 Hz masih menunggu pengujian native.

## Salin bagian ini untuk setiap pelaksanaan

**Run ID, tanggal, zona waktu, commit dan penguji** —  
**Windows build, CPU, jumlah prosesor logis, GPU, driver dan RAM** —  
**Monitor, Hz aktif, resolusi, skala dan mode daya** —  
**Versi Rust, CLI, Desktop dan tipe paket tanpa identitas** —  
**Profil uji terisolasi terverifikasi** —

| Uji data | Hasil | Catatan |
| --- | --- | --- |
| Jumlah percobaan, exit dan keberadaan laporan | — | — |
| CLI interaktif, probe dan Desktop, meter 5 jam serta mingguan | — | — |
| Reset sumber dan reset lokal | — | — |
| Penghitung sebelum dan sesudah, keterbatasan resolusi | — | — |
| Durasi median, terburuk dan memori puncak CLI | — | — |
| Hook terminal, Desktop dan dua sesi bersamaan | — | — |
| Penanda asal, event terlambat dan dukungan Interrupt | — | — |
| Format JSONL, ID ganda dan subagent | — | — |

| Skenario | Sampel | Memori menit 60 | CPU 5 menit | Catatan |
| --- | --- | --- | --- | --- |
| B01 idle | — | — | — | — |
| B02 working | — | — | — | — |
| B03 terbuka | — | — | — | — |

| ID uji | Kondisi dan langkah | Harapan | Aktual dan bukti anonim | Status |
| --- | --- | --- | --- | --- |
| U02 | Fokus dan sudut transparan | Klik di app bawah diterima | — | Belum diuji |
| U03 | Interval present p50, p95, p99 dan jeda | Lihat kriteria visual | — | Belum diuji |
| H04 | Latensi per host, median dan maksimum | < 1 detik | — | Belum diuji |

Tambahkan baris untuk seluruh kasus yang dijalankan. Status yang tersedia adalah Belum diuji, Lulus, Gagal, Terblokir atau Tidak berlaku dengan alasan. Jangan melampirkan data mentah.

## Keputusan keluar

- [ ] Kuota terbukti terbaca tanpa mengakses kredensial.
- [ ] Event terminal dan Desktop lokal terbukti sampai.
- [ ] Pemilik menilai animasi 165 Hz mulus dan klik tembus benar.
- [ ] Memori idle di bawah 30 MB setelah satu jam, dengan CPU tercatat.
- [ ] Setiap penyimpangan punya keputusan dan bukti pengujian ulang.
- [ ] Pemilik menyetujui lanjut ke v0.1.

**Keputusan saat ini** tetap pada Fase 0.  
**Alasan, tindak lanjut, penanggung jawab dan tanggal review** —

## Bukti untuk perluasan 1.5

Riset sumber selesai. Seluruh uji host, media dan performa berikut **belum dijalankan**.

| ID | Host atau kondisi yang perlu dicatat | Versi dan hasil |
| --- | --- | --- |
| X01–X04 | Jumlah sesi, arah, interupsi, FPS dan DPI | — |
| X05–X06 | Codex CLI dan Desktop native, trust, identitas, bucket | — |
| X07–X08 | Antigravity App, CLI, IDE, Background dan satuan kuota | — |
| X09–X11 | Spotify, browser, materi lokal sintetis dan waktu cover | — |
| X12 | Overhead setiap adapter dan gabungan | — |

Pisahkan laporan per host dan build. Catat status aktivitas, perhatian dan kuota sendiri-sendiri. Lampirkan hanya bukti yang disamarkan.

## Bukti performa 1.6

O01–O06 dan X12 belum diukur. Catat hasil di [benchmark.csv](benchmark.csv) per cakupan proses sesuai [prosedur](PERFORMA.md). Simpan versi host, DPI, driver, perangkat dan mode daya untuk tiap run. Peninjauan SVG dan tes logika prototipe tidak membuktikan performa native.
