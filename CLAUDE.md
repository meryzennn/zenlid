# Zenlid untuk Claude Code

@AGENTS.md

Jika impor tidak aktif, baca [AGENTS.md](AGENTS.md) dahulu. Aturan proyek dipelihara di sana.

## Titik masuk per tugas

- Untuk pembuktian baru, baca [Fase 0](docs/FASE-0.md) dan [hasil aktual](docs/temuan.md). Mulai dari tugas paling awal yang belum selesai dan relevan dengan permintaan.
- Untuk data Claude, baca [kontrak](docs/KONTRAK-DATA.md) dan [privasi](docs/PRIVASI.md). Pisahkan proses yang menjalankan agen pengembang dari sesi Claude uji. Jangan mendaftarkan hook ke sesi pengembang.
- Untuk jendela, baca [arsitektur](docs/ARSITEKTUR.md) dan [UX](docs/UX.md). Gunakan data contoh sampai pengujian sumber data selesai.

Jangan menjalankan probe berulang sebagai bagian dari startup pengembangan, tes unit, atau build. Semua event bertanda `ZENLID_PROBE=1` diabaikan helper. Bila profil uji Desktop belum terkonfirmasi, lanjutkan pekerjaan fixture dan catat uji Desktop sebagai tertunda.

## Riset 1.6

Aturan stdout helper Claude khusus untuk Claude. Periksa [riset agen](docs/RISET-AGEN.md) sebelum merancang adapter lain. Gunakan contoh sintetis untuk [kartu](docs/ANIMASI-KARTU.md) dan [media](docs/MUSIK-DAN-LIRIK.md). Jangan menafsirkan izin riset sebagai izin mengubah akun atau menjalankan pengujian nyata.

## Acuan desain

[DESIGN.md](DESIGN.md) dan [token](design/tokens.json) mendefinisikan tampilan. Prototipe HTML hanya untuk review. Pertahankan renderer native. Bedakan anggaran awal B01–B03 dari sasaran optimasi O01–O06 di [protokol pengukuran](docs/PERFORMA.md).
