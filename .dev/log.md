# Log pengembangan

Catatan singkat untuk melanjutkan kerja. Bukti lengkap ada di [temuan](../docs/temuan.md).

## 28 Desember 2026

### Selesai

- Pratinjau Claude pasif: antrean izin, durasi, sesi berakhir dan izin subagent di kartu induk.
- Hook diuji dengan Claude Code 2.1.358 di profil uji: bekerja, izin disetujui, izin ditolak, dua sesi dan subagent.
- Event hook yang datang terlambat tidak lagi hilang. Helper menunggu paling lama 250 ms. Batas ini masih usulan di PRD.
- Isi panel tidak lagi bergeser miring saat membuka. Jendela berukuran tetap, hanya bentuknya yang bergerak.
- Jadwal frame diperbaiki di 165 Hz. Refresh terlewat saat membuka turun dari 15,9% ke 7,0%. Belum diukur ulang setelah jendela dibuat berukuran tetap.
- Notch mengikuti perubahan skala layar. 100, 125 dan 150% sudah diuji.
- Keputusan pemilik K20: notch hanya muncul di monitor utama.

### Status repo

- Semua pekerjaan sampai log ini sudah di-push ke `origin/main`.
- CI terakhir yang dipastikan hijau adalah `fef2d7d`. Commit sesudahnya hanya mengubah catatan.

### Terhenti

- Pengukuran RAM dan CPU saat diam (B01) dihentikan setelah 271 sampel, sekitar 4,5 menit, karena PC akan dimatikan. Tidak dihitung sebagai run.
- Build yang diukur berawalan SHA-256 `2ed8d928fdd342db`. Run valid B01-01 memakai build lama, jadi rencananya diulang menjadi 3 × 60 menit pada satu build.

### Lanjut dari sini

1. Ulangi B01 saat PC bisa ditinggal. Layar harus tetap menyala dan tidak ada aplikasi layar penuh. Perintah per run:

   ```powershell
   powershell -ExecutionPolicy Bypass -File tools\Measure-NotchIdle.ps1 -Seconds 3600 -OutputDirectory "$env:TEMP\zenlid-b01-1"
   ```

   Ganti nama folder untuk setiap run. Skrip tidak mencegah PC sleep.
2. Claude Desktop (P0-02 dan P0-03) menunggu akun Windows khusus uji.
3. Belum diuji: Esc saat Claude menulis, `Notification` setelah izin lama didiamkan, `StopFailure`, penukaran atau pencabutan monitor, serta layar 60 dan 100 Hz.
4. Fase 0 belum selesai. Jangan mulai v0.1 sebelum syarat keluar terbukti dan pemilik setuju.

### Lingkungan

- Rust tidak ada di PATH. Toolchain berada di `%TEMP%\zenlid-p0-01-rust` dan bisa hilang jika folder Temp dibersihkan.
- Hook uji masih terpasang di profil `%LOCALAPPDATA%\Zenlid\test\67a9b954df464d34ba8464094ce48f6d`. Konfigurasi Claude utama tidak diubah.
- Skala monitor utama sudah kembali ke 100%.
