# Protokol RAM, CPU dan animasi Windows 11

[PRD](../PRD-Zenlid.md) · [Pengujian](PENGUJIAN.md) · [Lembar hasil CSV](benchmark.csv) · [Temuan](temuan.md)

**Hasil pengukuran native** dicatat di [temuan](temuan.md). Angka 15 MB berasal dari pengamatan pemilik terhadap Nusa. [Panduan Nusa](https://nusalabs.app/help/) memberi konteks mengenai rendering saat ada gerakan. Belum ada bukti yang memastikan versi, kolom memori, fitur aktif, lama pemakaian dan cakupan proses pada pengamatan itu. Jangan menyatakan bahwa Nusa selalu memakai 15 MB atau Zenlid pasti mencapainya.

## 1. Dua keputusan yang berbeda

**B01–B03** adalah kriteria awal yang dipertahankan dari PRD. Ukur proses utama. **O01–O06** adalah sasaran optimasi yang diusulkan, dengan total seluruh proses tambahan Zenlid sebagai angka pembanding. Catat hasil keduanya. Lulus B01 dengan 22 MB masih menyisakan selisih 7 MB terhadap O01 bila tidak ada proses tambahan. Contoh ini hanya perhitungan.

| ID | Beban tetap selama pengukuran | RAM | CPU |
| --- | --- | --- | --- |
| B01 | Notch diam, tanpa audio dan agen aktif | < 30 MB | < 0,5% |
| B02 | Satu agen dengan indikator aktif 30 fps | < 35 MB | < 1% |
| B03 | Panel Agents terbuka | < 60 MB | < 3% |
| O01 | Notch tertutup, jam statis antarperubahan menit, listener pasif aktif | ≤ 15 MB | < 0,1% |
| O02 | Musik, cover 22 DIP, indikator berjalan, tanpa agen | ≤ 20 MB | < 0,3% |
| O03 | Satu agen bekerja dengan ring, tanpa musik | ≤ 20 MB | < 0,3% |
| O04 | Tiga agen, rotasi otomatis 4 detik, tanpa musik | ≤ 25 MB | < 0,5% |
| O05 | Tiga agen berjalan di belakang panel lirik lokal, musik dan timeline aktif, rotasi tertahan | ≤ 30 MB | < 1% |
| O06 | Panel Agents terbuka dengan tiga sesi, kuota, jam dan musik | ≤ 40 MB | < 2% |

**Uji tambahan X12** menggabungkan notch tertutup, tiga agen dan musik. Ukur 20 peralihan pada 165 Hz. Laporkan lonjakan CPU, memori dan kelancaran. Uji ini melengkapi O04 dan O05, yang memisahkan sumber beban.

## 2. Apa yang dihitung

- Gunakan Windows Performance Monitor, `Process / Working Set - Private` dan `ID Process`. Catat byte mentah, 1 MB = 1.000.000 byte. Catat juga working set total dan private bytes secara terpisah bila menelusuri lonjakan. Ketiganya tidak dapat ditukar. Memori GPU, DWM dan shared DLL dilaporkan terpisah bila relevan.
- RAM tabel adalah sampel menit ke-60. Untuk mencegah salah tafsir satu titik, laporkan median, p95 dan puncak 300 detik terakhir serta puncak seluruh run. Simpan peak startup dan peak refresh CLI. Hindari pemangkasan working set buatan, restart sesaat sebelum pengukuran, atau mematikan fitur diam-diam.
- CPU dinyatakan sebagai persen kapasitas mesin. Hitung `100 × Δ(user_seconds + kernel_seconds) / (Δwall_seconds × logical_processors)` pada 300 detik terakhir. Bila alat sudah memberi persentase terhadap total mesin, gunakan langsung. Pada mesin 12 thread, 3,6 detik CPU selama 300 detik adalah 0,1%. Jangan membulatkan sebelum membandingkan.
- Kelompok **utama** memakai PID zenlid.exe. Kelompok **tambahan** mencakup proses yang dimulai khusus untuk Zenlid, misalnya helper, Settings ketika terbuka, CLI kuota dan App Server khusus. Laporkan **total** sebagai penjumlahan pada timestamp sama. CPU mencakup proses singkat yang sudah berhenti. Jangan menjumlahkan puncak yang terjadi di waktu berbeda. Gunakan rekaman proses beresolusi cukup untuk probe singkat atau tandai puncaknya belum tertangkap.
- Claude, Codex, IDE dan pemutar yang sudah dijalankan sendiri oleh pengguna dimasukkan dalam kondisi pembanding sistem. Pisahkan kenaikan beban dengan mengulang skenario yang sama saat Zenlid mati. Jika ada proses bersama yang tidak dapat diatribusikan, tandai keterbatasannya.

## 3. Pelaksanaan yang bisa diulang

1. Catat commit, build Windows, CPU, thread logis, GPU dan driver, RAM, skala, resolusi, refresh dan mode daya. Gunakan release x64, tanpa debugger. Catat juga host, versi adapter, penggunaan data sintetis atau nyata dan kebijakan refresh. Tutup alat pratinjau HTML saat menguji native.
2. Jalankan kondisi pembanding dan ukur. Mulai ulang build untuk setiap run independen. Nyalakan hanya komponen yang ditetapkan skenario. Gunakan fixture dulu lalu ulangi dengan host yang telah disetujui. Ulangi O01 setelah buka-tutup panel agar cache yang tertinggal terlihat.
3. Rekam minimal 60 menit dengan interval 1 detik per run. Ambil tiga run per skenario. Jika tiga run memenuhi kedua angka maka tandai lulus. Catat batas yang terlewati pada satu run sekalipun. Yang tidak terukur tetap berstatus belum diuji.
4. Untuk refresh dan perubahan ukuran, ulangi buka-tutup 30 kali pada monitor 60, 100 dan 165 Hz. Target adaptif masing-masing 60, 50 dan 55 fps. Catat present interval p50, p95, p99 selama gerakan, jumlah frame tersendat terhadap interval target dan apakah judul bergeser. Render indikator 30 fps terpisah dari transisi.
5. Simpan hasil ringkas per run ke [benchmark.csv](benchmark.csv), satu baris untuk masing-masing cakupan `main` dan `total` bila diperlukan. Lampirkan lingkungan dan keputusan ke [temuan](temuan.md). Setelah kandidat rilis tersedia, periksa pertumbuhan memori, handle dan jumlah worker sesudah 24 jam.

### Menjalankan beban sintetis v0.1

Tutup Zenlid lebih dulu. Dari root repo, gunakan PowerShell setelah membangun rilis MSVC. Setiap direktori keluaran harus baru.

```powershell
foreach ($id in 'B01','B02','B03') {
    .\tools\Measure-NotchIdle.ps1 -Scenario $id -Seconds 5 -OutputDirectory "$env:TEMP\zenlid-$id-$([guid]::NewGuid())"
}
```

Lima detik hanya memeriksa jalur pengukuran. Untuk pengukuran penuh ganti `-Seconds 5` dengan `-Seconds 3600 -Runs 3`. `B01` menampilkan jam tanpa sesi aktif, `B02` satu sesi bekerja dengan cincin animasi Windows aktif, `B03` panel Agents dengan enam sesi. Ketiganya memakai renderer native tanpa akun, pemutar musik atau proses CLI. Jangan menyamakan hasilnya dengan beban host nyata. `workload_mismatch` berarti aplikasi tidak mengonfirmasi beban yang diminta. `primary_fullscreen` merupakan label classifier, bukan verifikasi mode aplikasi lain.

## 4. Jika O01 meleset

| Urutan eksperimen | Bandingkan | Hal yang dicari |
| --- | --- | --- |
| 1 | Proses kosong, lalu window pasif | Batas minimum proses dan window |
| 2 | Surface 440 × 32 dibanding panel 540 × 304 | Surface besar yang belum dilepas saat panel tutup |
| 3 | Teks, ikon dan ring satu per satu | Cache glyph, font fallback dan timer yang masih membangunkan UI |
| 4 | Hook pasif lalu kuota dengan CLI terpisah | Biaya listener dibanding lonjakan saat mengambil angka |
| 5 | Musik, pergantian lagu cepat dan lirik lokal | Decoder menyimpan sumber besar, sampul usang, antrean tak terbatas |
| 6 | DirectComposition dan pembanding Direct2D software dengan UpdateLayeredWindow | Trade-off RAM, CPU, frame dan ketepatan transparansi pada DPI sama |

Untuk dua buffer BGRA 32-bit pada 150%, 440 × 32 DIP menjadi 660 × 48 × 4 × 2 = 253.440 byte. Panel 540 × 304 DIP menjadi 810 × 456 × 4 × 2 = 2.954.880 byte. Itu hanya ukuran piksel mentah. Driver, padding, duplikasi surface, cache, heap dan pemetaan memori menentukan angka aktual. Jangan menyamakan hitungan piksel dengan RAM privat proses.

**Pilihan awal** satu proses UI Rust, Settings hidup hanya saat dibuka, event alih-alih loop polling cepat, cache satu cover aktif dan satu decode sementara, tanpa WebView di overlay. Saat tidak ada perubahan, targetkan nol present berulang. Refresh jam tetap boleh sekali per menit. Selama tersembunyi karena fullscreen atau idle, timer 50 ms hanya membaca posisi kursor; notch yang tersembunyi tidak menggambar. Saat layar mati atau suspend timer ini juga berhenti. Ukur dulu sebelum mengganti renderer.
