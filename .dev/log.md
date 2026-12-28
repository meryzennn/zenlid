# Log pengembangan

Catatan singkat untuk melanjutkan kerja. Bukti lengkap ada di [temuan](../docs/temuan.md).

## 28 Desember 2026 — P0-04 / U04 · Drag saat kabar baru

- Klik lama batal saat pointer meninggalkan banner. Jika kabar baru tiba di tengah drag lalu pointer kembali, tab Music dan kedua permintaan tetap utuh. Klik baru dapat membuka Agents. RTK: format workspace, Clippy aplikasi, 12 tes, build rilis dan uji startup lulus. Dua prompt awal tidak dipakai untuk aksi berizin.
- Empty Agents cocok dengan frame 12: panel 540 × 234 DIP; screenshot release 96 DPI via Orca menunjukkan ring, judul, helper dan footer terpusat. Region HWND 540 × 234 px pada offset (11, 0); header `Demo offline` karena listener sengaja tidak ada. `--empty-preview` membuka panel kosong tanpa listener; `--idle-preview` tetap kompak untuk ukur B01. Format, app Clippy, startup test dan build release lulus. Ukur idle 5 detik valid (6 sampel, nol bentuk tak terduga), bukan B01.
- U02: di HWND rilis kompak, titik tengah/atas memukul notch dan dua sudut bawah keluar dari hit-test region. Pointer dan fokus tetap. Belum ada klik fisik ke aplikasi latar.
- W01: pada dua monitor aktif, HWND release `--idle-preview` berada di `DISPLAY1` utama; monitor kedua `DISPLAY2` ada di koordinat negatif. Foreground dan pointer tidak berubah; preview ditutup via pesan.
- H04: helper Claude kini memakai counter QPC monoton lintas proses; field dan `docs/KONTRAK-DATA.md` tidak lagi menyiratkan Unix milliseconds. Format, Clippy workspace, seluruh tes workspace (11 app, 1 startup app, 26 core, 5 hook, 1 startup hook), build workspace rilis MSVC, smoke test app rilis, dan `cargo doc --locked --workspace --no-deps` lulus via RTK.
- Status dokumen diselaraskan: Fase 0 aktif, v0.1 belum dimulai; ringkasan P0-02–P0-06 kini cocok dengan bukti tercatat. Contoh `at` juga memakai fixture counter QPC, bukan Unix milliseconds. Perubahan dokumentasi saja; tidak ada tes yang dijalankan ulang.
- Rust stable MSVC 1.101.0 dipasang di `D:\Rust`; `CARGO_HOME` dan `RUSTUP_HOME` disetel ke sana, PATH user menunjuk `D:\Rust\cargo\bin`. Rustfmt, Clippy, Cargo dan rustc diverifikasi. Bootstrap sementara di C dibersihkan.

## 28 Desember 2026 — P0-04 / W03 · Explorer

- `TaskbarCreated` memulihkan posisi dan topmost di monitor utama tanpa mengambil fokus atau mengganggu tab, pin dan antrean. Sinyal sintetis serta peluncuran instance kedua lulus pada rilis Windows lewat RTK. Explorer tidak direstart.

## 28 Desember 2026 — P0-04 / W03 · Suspend dan resume

- Notch berhenti saat suspend, memeriksa monitor utama lagi saat bangun, dan tidak muncul bila layar masih mati. Kabar yang masih menunggu dan tab terakhir tetap tersimpan. Alat ukur mencatat `system_suspend`. Semua diuji dengan notifikasi sintetis lewat RTK; sleep fisik belum diuji.

## 28 Desember 2026 — P0-04 / W03 · Pemulihan renderer

- Galat perangkat grafis yang dapat dipulihkan memicu satu percobaan menggambar ulang setelah 250 ms tanpa mereset tab, pin atau antrean. Verifikasi native tiga galat sintetis dan build rilis lewat RTK lulus. Belum diuji dengan reset GPU, sleep atau restart Explorer nyata.

## 28 Desember 2026 — P0-04 / U05 · Judul panjang

- Judul yang tidak muat dipotong dengan elipsis DirectWrite. Terlihat pada notch tertutup dan panel Music dengan judul sintetis. RTK: 12 tes aplikasi, Clippy, build rilis dan smoke test lulus. Skala teks Windows belum diuji.

## 28 Desember 2026 — P0-04 / U05 · Kontras tinggi

- Notch mengikuti warna sistem saat Windows mengaktifkan tema kontras. Pergantian terang, gelap dan normal diverifikasi lewat palet sintetis pada jendela native. RTK: 11 tes aplikasi, Clippy, build rilis dan smoke test lulus. Skala teks besar dan perubahan tema lewat Settings belum diuji.

## 28 Desember 2026 — P0-04 · Header panel

- Agents menampilkan total sesi lintas halaman. Ikon audio merah muda di demo membuka Music dan menjaga pin serta antrean. Preview Claude tidak menampilkan pintasan audio. Verifikasi native, 10 tes aplikasi dan build rilis lewat RTK lulus.

## 28 Desember 2026 — P0-04 · Gulir

- Sisa langkah roda hilang setelah jeda 250 ms. Daftar yang menyusut di tengah gestur tidak memindahkan tab. Build rilis, 10 tes aplikasi dan verifikasi empat sesi sintetis lewat RTK lulus. Tidak ada pengukuran panjang atau akses akun.

## 28 Desember 2026 — P0-04 · Navigasi izin

- Banner demo dan Claude membuka Agents tanpa mengubah antrean. Klik dibatalkan jika sesi teratas berganti sebelum tombol mouse dilepas. Build rilis dan verifikasi native lewat RTK lulus. Tidak ada probe akun.

## 28 Desember 2026 — P0-05

- Saat efek animasi Windows dimatikan di tengah rotasi, notch mempertahankan kartu terakhir yang terbaca; bentuk langsung mencapai target dan cincin menjadi statis.
- Build rilis baru dan smoke test native lewat RTK lulus. Perubahan preferensi disimulasikan di aplikasi; pengaturan Windows tetap sama. B01 panjang tetap ditunda.

## 28 Desember 2026 — P0-04 / U01

- Hover mempertahankan tenggat 200/400 ms saat ada perubahan tata letak layar selama pointer masih di sisi yang sama terhadap bentuk notch. Uji jam simulasi dan uji jendela rilis lewat RTK lulus; tidak ada pengukuran panjang atau perubahan pengaturan layar.

## 28 Desember 2026 · 07.02 WIB — P0-02

- Demo native **Agents › Test limits** menampilkan enam skenario meter Claude. Panel, kartu tertutup, pin dan antrean sudah diperiksa di 96 DPI. Tidak ada probe akun.
- Build rilis baru tersedia. Pengukuran panjang tetap ditunda. Gunakan RTK untuk perintah terminal sesuai `AGENTS.md`.
- Ringkasan alat `Test-UsageReport.ps1` membedakan data parsial, tidak tersedia dan rusak. Sembilan skenario sintetis lolos lewat RTK. Tidak ada probe akun atau perubahan pada executable.


## 28 Desember 2026 · 06.49 WIB — P0-06 dilanjutkan

- Batch pada `1687438` dengan build `2ed8d928fdd342db…` berhenti pukul 06.50 WIB setelah 52 detik. Notch tersembunyi pada sampel ke-53. Penyebab tidak terekam. Tidak ada run valid dari batch ini atau proses yang masih mengukur.
- Hasil parsial di `$env:TEMP\zenlid-b01-20261228-t4jf2dm8\B01-01`. Alat sekarang mencatat alasan interupsi di `summary.json` untuk run berikutnya. Jangan ulangi tiga jam pengukuran tanpa persetujuan pemilik.

P0-04 / W02: detektor layar penuh diuji langsung pada dua monitor tanpa mengambil fokus. Event foreground nyata masih perlu diperiksa. Build rilis baru `5df7b9a256eb44a8…` lulus uji alat lima detik. Belum ada pengukuran satu jam pada build ini.

P0-06: alat ukur menutup preview miliknya jika persiapan gagal dan tidak menyentuh preview yang sudah terbuka. Lima skenario singkat lolos lewat RTK. Tidak ada build baru atau pengukuran panjang.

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

- `cargo` tidak ada di PATH sesi ini. Toolchain stable MSVC ada di `D:\Rust\cargo` dan `D:\Rust\rustup`; cek dijalankan dengan path eksplisit.
- Hook uji masih terpasang di profil `%LOCALAPPDATA%\Zenlid\test\67a9b954df464d34ba8464094ce48f6d`. Konfigurasi Claude utama tidak diubah.
- Skala monitor utama sudah kembali ke 100%.

### Koreksi UI frame 12

- Ring empty state kini memakai aksen abu-abu dan ketebalan sesuai frame 12; judul kosong tampil `Agents · 0` inline. Screenshot rilis diperiksa melalui Orca; preview ditutup setelah capture.
- `cargo fmt --all -- --check`, Clippy app, startup test (1) dan build rilis lulus.
- Footer memakai pill 36 DIP, latar `#171719` dan tab aktif inset `#2B2B2B`; Agents/Music serta aksi debug tetap ada.
- Screenshot rilis cocok secara visual. Klik pointer tidak diuji karena Orca perlu membawa app ke foreground.
- Header tetap `Demo offline` karena preview tidak menjalankan listener. Navigasi lengkap masih lingkup v0.1, bukan Fase 0.
- Gate workspace lulus: fmt, Clippy, 44 tes, build rilis. Bukti host/Desktop, klik tembus, 165 Hz dan B01 satu jam masih kurang.
- Permintaan full frame 12 diterima; tab v0.1+ belum dimulai karena gate Fase 0 belum lulus.

### Pacing adaptif dan gate otomatis

- P0-05: transisi bentuk dan kartu dibatasi 75 fps dengan interval adaptif; monitor 165 Hz menargetkan 55 fps. Cincin tetap 30 fps.
- P0-02/P0-03: parser sintetis, pipe, dan helper pasif lulus. P0-04: jendela rilis membuka dan menutup dengan anchor tetap, sudut tembus dalam hit test Win32, dan tanpa mengambil fokus.
- Format, Clippy bertarget, 21 tes dan build rilis lulus. Tidak menjalankan B01, probe akun, atau pengukuran performa panjang. Gate Desktop dan penilaian visual tetap tertunda.

### P0-03: event subagent terlambat

- `Interrupt` dan prompt baru kini membatasi event subagent berdasarkan counter helper. Event lama tidak menghidupkan lagi kabar; event sah dalam giliran aktif tetap diterima.
- RTK: format, Clippy core, 21 tes bertarget dan build rilis lulus. Sembilan proses helper sintetis menguji isolasi profil dan transisi kabar di jendela rilis; semuanya keluar 0 tanpa output. Tidak menjalankan Claude atau B01.

### P0-03: latensi kabar sintetis

- Pada 12 event sintetis, teks kabar terlihat dalam median 181,7 ms, maksimum 184,0 ms sejak helper diluncurkan. Helper keluar dalam maksimum 24,8 ms tanpa pipe dan 18,3 ms dengan pipe aktif, masing-masing 12 sampel.
- Tidak ada perubahan kode atau konfigurasi. Preview ditutup. Ini bukan pengukuran latensi host nyata; H04 dan B01 belum lulus.

### P0-05: slot frame terlewat

- UI tidak lagi mengejar slot frame yang sudah lewat. Tes scheduler mencakup batas satu interval, keterlambatan di atasnya, dan jeda 200 ms.
- Format, Clippy app, enam tes bertarget, dan build rilis lulus lewat RTK. Transisi native menjaga anchor dan fokus. Tidak ada pengukuran present/CPU atau B01.

### P0-04: pemulihan release tanpa gangguan desktop

- Lima event sintetis masuk lewat helper rilis saat preview disembunyikan. Permintaan tertunda muncul setelah resume; permintaan yang sudah selesai tidak diputar ulang.
- Pesan perubahan tampilan mengembalikan preview dari monitor kedua ke monitor utama tanpa mengambil fokus. Preview ditutup; tidak ada perubahan kode, daya, pengaturan monitor, atau B01.

### P0-04: footer frame 12

- Pill `--empty-preview` dipusatkan, dengan ikon dan label Agents/Music. `Exit preview` terpisah dan kontrol demo tetap tersedia di mode Demo.
- Screenshot rilis dan navigasi sintetis diperiksa. Format, Clippy app, startup test, dan build rilis lulus lewat RTK. Preview ditutup; B01 tidak dijalankan.
- Header `--empty-preview` dirapikan. Music kosong memakai tinggi yang sama dengan Agents, tanpa kontrol playback palsu. Screenshot Music dan perpindahan tab pada build rilis diverifikasi, lalu preview ditutup.

### P0-04: UI native bersama

- Footer tengah dan header Agents dipakai oleh Demo, Claude, dan preview kosong. Kontrol debug dan paging tetap di luar pill. Kabar tidak memindahkan tab Music.
- Build rilis, format, Clippy, startup test, navigasi Demo, paging Claude empat sesi sintetis, dan preview kosong lulus melalui RTK. Preview ditutup. B01 dan pembangunan tab tahap lanjutan tidak dijalankan.

### P0-04: frame 02 kabar pasif

- Notch kabar ringkas meniru frame 02: cincin statis, judul sesuai jenis, alias dan alat, serta tindakan di kanan. Tidak ada tombol keputusan atau label asal host yang belum terbukti.
- Screenshot Bash, AskUserQuestion, dan demo di 96 DPI diperiksa. Format, Clippy app, startup test klik pasif, dan build rilis lulus lewat RTK. Preview ditutup tanpa menjalankan Claude atau B01.
- Uji rilis dua permintaan: klik tindakan membuka Agents tanpa menyelesaikan izin. `SessionEnd` pertama menyisakan banner; yang kedua menghapus banner dan menampilkan panel kosong.

### P0-04: frame 03 panel Agents

- Panel Demo memakai kartu depan bertumpuk dan dua sesi ringkas. Tata letak gambar dan hit test memakai geometri yang sama. Kabar mempertahankan pin dan memindahkan daftar ke bawah banner.
- Format, Clippy aplikasi, startup test, build rilis, klik, dan gulir sintetis lulus lewat RTK. Screenshot rilis 96 DPI diperiksa. Preview ditutup; host nyata dan B01 tidak dijalankan.
