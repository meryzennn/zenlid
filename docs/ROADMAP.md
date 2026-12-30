# Roadmap dan batas versi

[Beranda](../README.md) · [PRD](../PRD-Zenlid.md) · [Daftar pengujian](PENGUJIAN.md)

Pengembangan v0.1 (A1–A7) berjalan bersamaan dengan pembuktian Fase 0 sesuai [K21](KEPUTUSAN.md). Kerjakan bagian yang siap sambil menunggu bukti pengguna. Nomor 1.6 menunjuk revisi dokumen, bukan versi aplikasi.

## Fase 0 · Buktikan risiko utama

Urutan lengkap dan kriteria per tugas ada di [panduan Fase 0](FASE-0.md). Sesudah P0-01, jalur data P0-02/03 dan visual P0-04/05 dapat diuji terpisah. Keduanya bertemu di P0-06.

**Syarat keluar Fase 0** mencakup kuota yang terbaca tanpa mengakses kredensial, hook terminal dan Desktop lokal yang terbukti, animasi adaptif mulus pada monitor 165 Hz, dan private working set di bawah 30 MB setelah satu jam diam. Catat CPU, selisih terhadap [O01](PERFORMA.md) dan kelayakan sumber data. Pemilik meninjau hasil sebelum rilis.

## Riset 1.5 · Penilaian per host

| Urutan usulan | Hasil yang dicari | Bukti sebelum ditawarkan |
| --- | --- | --- |
| X1 | Identitas sesi induk dan rotasi sintetis | X01–X04 |
| X2 | Claude dan Codex CLI, kemudian Desktop native. Status Codex CLI sudah dikerjakan (K37); Desktop belum diuji | X05–X06 dan uji per build |
| X3 | Antigravity App, CLI dan IDE. Hook sudah dikerjakan (K37); belum diuji di aplikasinya | X07–X08 |
| X4 | Artwork, pemisahan sumber dan waktu lirik | X09–X11 |
| X5 | Pemakaian gabungan dan perluasan ke Gemini CLI atau Copilot CLI | X12 dan tinjauan kontrak per host |

Gunakan [matriks tambahan](PENGUJIAN.md). Riset dapat ditinjau sejak Fase 0. Setiap adapter tetap nonaktif sampai disetujui dan diuji. Tidak ada komitmen meluncurkan semua integrasi pada v0.1.

## v0.1 · Agents dan Music

| ID | Hasil kerja | Tergantung pada | Bukti minimum |
| --- | --- | --- | --- |
| A1 | Normalisasi limit, cache, reset dan ambang | P0-02 | D01–D03 |
| A2 | Sesi, notifikasi, antrean dan durasi | P0-03 | H01–H04 |
| A3 | Pembacaan JSONL, agregasi dan estimasi biaya | Sampel terverifikasi | D04–D05 |
| A4 | Setup agen dengan persetujuan sekali, penghapusan hook dan pemulihan | Hasil kompatibilitas host | C01–C03 |
| A5 | Panel Agents dengan detail Claude, Music dan navigasi | A1–A3, P0-05 | U01–U05, M01–M02 |
| A6 | Settings, monitor dan layar penuh | A4–A5, pilihan toolkit | W01–W03 |
| A7 | Uji pemakaian harian | A1–A6 | B01–B03 dan catatan 14 hari |

Kirim versi uji hanya dengan halaman yang berfungsi. Target keluar mengikuti PRD, yaitu angka cocok dengan sumber, ambang B01–B03 tercapai dan 14 hari pemakaian pemilik tanpa crash. Animasi demo tidak menjadi bukti integrasi.

## v0.5 · Fitur harian

| ID | Hasil kerja | Kondisi sebelum ditampilkan |
| --- | --- | --- |
| B1 | Lirik. Sudah dikerjakan lebih awal atas arahan pemilik (K35) | Koreksi per lagu dan tampilan fokus 7 baris tersedia; M03 dengan 10 lagu masih belum selesai |
| B2 | Pomodoro, countdown dan stopwatch. Sudah dikerjakan lebih awal atas arahan pemilik (K28, K31) | Pemulihan resume diuji sintetis; F01 fisik masih menunggu pemilik |
| B3 | Shelf. Rak file sudah dikerjakan lebih awal atas arahan pemilik (K29) | Drop OLE menolak hasil kosong; F02 di browser, Discord dan VS Code masih menunggu |
| B4 | System. Sudah dikerjakan lebih awal atas arahan pemilik (K30) | Sampling saat terlihat sudah dibuktikan; F03 perbandingan Task Manager, dua GPU dan GPU tanpa penghitung masih menunggu perangkat |
| B5 | Weather. Sudah dikerjakan lebih awal atas arahan pemilik (K33) | Offline/cache dan fitur mati diuji; izin lokasi ditolak dan refresh 30 menit masih menunggu |
| B6 | Keputusan izin opsional | Preview pasif dan korelasi per sesi tetap; H05–H06 untuk keputusan langsung masih tergate v0.5 |
| B7 | Pengaturan fitur dan urutan tab. Sudah dikerjakan lebih awal atas arahan pemilik (K34) | Fitur mati tidak membuat pekerjaan latar belakang |

Anggaran diam tetap berlaku dengan semua fitur aktif. Fitur keputusan tetap mati jika alur kembali ke host belum terbukti. Penundaan fitur yang menjadi syarat keluar perlu keputusan pemilik.

## v1.0 · Kelengkapan dan distribusi

- [ ] Tambah clipboard dengan penyimpanan terlindungi, Tasks, HUD, jadwal salat, indikator privasi, tema dan aksesibilitas. Jalankan F05–F07.
- [ ] Evaluasi identitas paket dan izin notifikasi Windows. Catat bila ditunda sesuai PRD.
- [ ] Lisensi MIT sudah dipilih (K36). Putuskan model distribusi, sertifikat dan dukungan. Periksa atribusi semua aset dan dependensi.
- [ ] Uji instalasi per pengguna, pembaruan, rollback dan uninstall pada dua PC. Installer dan pembaruan otomatis sudah ada (K51, K52) dan lulus uji terisolasi di satu PC. Jalankan R01–R03, termasuk uji 24 jam.
- [ ] Hasilkan installer, ZIP dan hash SHA-256 dari build yang sama lewat `tools/package.ps1`; skripnya sudah ada, penerbitannya belum. Sertakan perubahan, batasan yang diketahui dan langkah pemulihan.

Tunda OCR, kurs, kalender, terjemahan dan pengingat minum sampai setelah v1.0. Maskot sudah dikerjakan lebih awal atas arahan pemilik (K48). Nilai kesiapan Codex dan Antigravity per host sesudah pembuktian awal.

## Definisi selesai untuk setiap tugas

Perilaku normal dan kondisi gagal diuji. Pemeriksaan otomatis relevan lulus. Bukti manual memuat versi, konfigurasi dan hasil. Tidak ada data pribadi pada fixture atau log. Jika perilaku produk berubah, perbarui PRD, dokumen terkait dan catatan keputusan dalam perubahan yang sama.
