# Rencana pengujian dan kriteria penerimaan

[Beranda](../README.md) · [Isi hasil](temuan.md) · [Roadmap](ROADMAP.md)

Utamakan tes deterministik di core. Gunakan jam masukan, payload sintetis, proses tiruan dan direktori uji. Uji host dan GPU secara terpisah dari CI.

## Matriks uji

| ID | Skenario | Syarat lulus |
| --- | --- | --- |
| D01 | Laporan penuh, sebagian, null, kosong, rusak atau jenis baru | Tidak crash, meter lain tetap benar, tidak membuat 0% palsu |
| D02 | Respons terlambat, status line hanya mingguan, umur 15 menit dan 6 jam | Tiap jendela memakai observasi terbaru dan batas usia yang tepat |
| D03 | 69 → 70 → 70 → 93 → reset | Satu kabar per ambang, satu pemulihan setelah konfirmasi |
| D04 | JSONL terpotong, baris sama muncul lagi, file dipangkas, model tak dikenal | Hitungan terakhir per ID, tanpa hitung ganda atau harga rekaan |
| D05 | Tengah malam, pindah zona, reset, angka batas | 999, 1k, 999M dan 1.0B masing-masing untuk 999, 1.000, 999.499.999 dan 999.500.000 |
| H01 | Setiap event PRD 5.2 termasuk event asing dan subagent | Sesi, durasi dan prioritas sesuai tabel. Idle setelah 30 menit tanpa event kerja |
| H02 | Dua sesi menunggu dan notifikasi terlambat | Antrean tertua dahulu, tidak ada kabar ganda untuk permintaan sama |
| H03 | Pipe hilang, sibuk, versi pesan asing, probe | Helper pasif keluar 0, tanpa output, target < 50 ms dan binary < 500 KB |
| H04 | Terminal dan Desktop lokal sendiri lalu bersamaan | Identitas sesi tidak bercampur. Dari penerimaan PermissionRequest sampai frame kabar < 1 detik pada setiap sampel terlihat |
| H05 | v0.5, dua permintaan, klik cepat, isi berubah dan timeout | Tidak ada izin otomatis atau izin untuk item berbeda. Tidak ada keputusan terlambat |
| H06 | Host merespons, app mati, koneksi putus atau layar tersembunyi | Kontrol tidak aktif, kebijakan host berlaku dan sesi tidak menggantung |
| C01 | Connect dua kali lalu Disconnect pada profil uji | Entri tunggal, urutan kunci dan hook lain terjaga |
| C02 | JSON rusak, izin tulis gagal, perubahan bersamaan | Tidak ada penimpaan atau kehilangan pengaturan pihak lain |
| C03 | Status line lama, Unicode, spasi dan versi CLI berbeda | Keluaran lama terjaga atau sambungan dibatalkan tanpa perubahan |
| U01 | Hover 199/200 ms dan keluar 399/400 ms dengan jam simulasi | Transisi hanya setelah deadline. Klik langsung membuka tujuan |
| U02 | Sudut transparan pada empat titik, tengah notch dan transisi | Klik luar sampai ke aplikasi di bawah. Klik isi tidak merebut fokus editor |
| U03 | Target berubah pada 120 ms; simulasi 30/50/55/60/72/75 fps | Posisi dan kecepatan kontinu. Selisih posisi lintas laju < 0,1 DIP pada waktu identik |
| U04 | Kabar masuk saat panel terbuka, pointer kembali dan drag | Tetap di halaman semula, tidak menutup saat drag |
| U05 | Animasi dimatikan, judul panjang, teks besar dan kontras tinggi | Bentuk langsung pindah, teks penting terbaca, status tidak bergantung warna |
| W01 | Dua monitor 100/165 Hz, DPI 100/125/150%, posisi negatif | Anchor stabil dan input sejalan dengan gambar |
| W02 | Layar penuh pada monitor sama dan berbeda, monitor dicabut | Hanya monitor terkait memicu sembunyi. Kembali ke monitor valid |
| W03 | Sleep, resume, Explorer restart dan kehilangan device | Pulih tanpa menggandakan instance atau memutar ulang notifikasi lama |
| M01 | Spotify, browser, aplikasi tanpa metadata, sumber ditutup | Lagu berubah < 1 detik, fallback dalam 2 detik setelah sumber hilang |
| M02 | Pause, seek, perubahan rate, volume ambigu | Timeline tetap benar, tombol tidak didukung nonaktif dan volume master tidak berubah |
| M03 | LRC multiwaktu, offset, baris kosong dan 10 lagu uji yang diizinkan | Sinkronisasi dalam 200 ms pada sampel terukur. Tidak ada data lirik dalam laporan |
| F01 | Fokus empat sesi, jeda, reset ganda dan sleep | Fase tepat dan tidak memulai fase otomatis setelah tidur |
| F02 | Explorer, browser, Discord dan VS Code, drag kedua arah | Copy dan move sesuai tindakan. Remove tidak menghapus file asli |
| F03 | Beban stabil, GPU tanpa penghitung dan panel tertutup | Selisih target ≤ 5 poin persentase dari Task Manager. Tidak ada sampling saat tertutup |
| F04 | Cuaca offline, izin lokasi ditolak dan fitur dimatikan | Umur cache jelas, pemilihan kota tersedia, tidak ada koneksi setelah dimatikan |
| F05 | Clipboard dikecualikan, Clear dan item ke-21 | Pengecualian dipatuhi, data tersimpan terlindungi, maksimal 20 |
| F06 | Lima kota, tanggal dan zona yang sama dengan jadwal resmi Kemenag | Catat setiap waktu dan selisihnya, maksimal 2 menit |
| F07 | Tasks, HUD, notifikasi ditolak, status perangkat tidak diketahui | Tugas bertahan, HUD 1,5 detik, tidak ada klaim sensor aman jika data hilang |
| R01 | Instal per pengguna, update dan rollback | Pengaturan terjaga, tidak perlu admin dan build lama bisa dipulihkan |
| R02 | Uninstall setelah pengguna menambah hook sendiri | Hanya integrasi Zenlid yang dihapus, berkas Shelf asli tetap ada |
| R03 | Dua PC, 24 jam dan inspeksi paket | Tidak ada pertumbuhan resource tak terkendali, file pribadi atau kegagalan pemulihan |

## Pengukuran performa

Uji release x64 tanpa debugger. Catat build, GPU dan driver, refresh aktif, resolusi, DPI, mode daya serta proses lain. B01–B03 mengukur proses utama. [O01–O06](PERFORMA.md) mengukur seluruh tambahan pada skenario optimasi. Isi [lembar bukti](benchmark.csv).

| ID | Keadaan | Private working set setelah satu jam | CPU rata-rata lima menit |
| --- | --- | --- | --- |
| B01 | Tertutup, tanpa audio dan animasi | < 30 MB | < 0,5% |
| B02 | Claude bekerja, cincin 30 fps | < 35 MB | < 1% |
| B03 | Panel terbuka | < 60 MB | < 3% |

1. Ukur private working set PID Zenlid dengan penghitung `Process / Working Set - Private` di Performance Monitor. Cocokkan PID melalui ID Process. Simpan angka byte dan nyatakan konversi yang dipakai. Usulan 1 MB = 1.000.000 byte. Jangan mengganti metrik dengan private bytes.
2. Sampel tiap detik, laporkan nilai pada menit 60, median dan maksimum lima menit terakhir. CPU total mesin = 100 × selisih detik CPU proses / (detik dinding × jumlah prosesor logis). Jika alat sudah menormalisasi, jangan membagi dua kali. Ukur proses CLI dan Settings terpisah.
3. Pada monitor 165 Hz, target transisi 55 fps (sekitar 18,18 ms per frame). Ulangi buka dan tutup 30 kali. Catat median, p95, p99 interval present **selama transisi**, jumlah jeda di atas dua interval target dan pengamatan visual. Pisahkan jeda diam dan frame cincin. Usulan batas review p95 ≤ 1,5 interval target, tanpa patahan berulang. Pemilik menilai kelancaran aktual.
4. Setelah animasi selesai, verifikasi tidak ada present kontinu. Perubahan menit jam dan perubahan data tetap boleh menggambar. Periksa ukuran release `zenlid.exe` < 5 MB. Ulangi pengukuran setelah 24 jam menjelang rilis.

Untuk H04 gunakan jam monoton yang dapat dibandingkan antarproses pada mesin yang sama. Catat waktu terima helper, terima UI dan present pertama. Laporkan keterlambatan host secara terpisah. Hasil simulator tidak menggantikan pengujian host.

## Matriks tambahan 1.5

| ID | Stimulus | Bukti lulus |
| --- | --- | --- |
| X01 | 0, 1, 2, 3 dan 10 sesi | Nol atau satu tanpa rotasi. Tiga bidang maksimum saat diam dan antrean adil |
| X02 | Stop atau izin pada 70, 140, 220 dan 310 ms | Sesi tepat, tidak ada label salah, izin langsung didahulukan |
| X03 | Pin, hover, klik peralihan, fullscreen dan reduced motion | Tidak membuka sesi pengganti. Tidak ada putaran tertunda diputar ulang |
| X04 | Profil berbeda, ID serupa, subagent dan replay | Kartu induk terpisah sesuai konteks, tanpa penggandaan terkonfirmasi |
| X05 | Codex CLI dan Desktop bersama, hook belum ditinjau lalu ditinjau | Tidak mengubah trust otomatis, tidak menambah konteks atau keputusan, asal yang tak terbukti tetap Unknown |
| X06 | Bucket Codex 15 menit, sekunder kosong, dua representasi meter | Label 15m dan satu nilai. Tidak ada meter mingguan palsu |
| X07 | Antigravity Stop dengan fullyIdle false, lalu true, pembatalan dan error | Background tidak memicu Done. Setiap alasan akhir dibedakan |
| X08 | Persen tersisa, jumlah tersisa, login tanpa kuota dan sumber tak dikenal | Tidak mencampur jumlah dan persen. Status agen tetap tampil |
| X09 | Lagu A → B → C, cover B terlambat, cover kosong dan dua lagu satu album | C tidak memakai cover usang. Tidak ada pencarian gambar web |
| X10 | Spotify, browser ambigu dan media lokal berizin | Tidak ada permintaan keluar untuk lirik Spotify atau sumber ambigu. Mode lokal tetap berfungsi |
| X11 | Pause, offset ±0,5 detik, seek, rate 1,5× dan 20 rotasi kartu | Baris sesuai timeline dan cover tetap stabil. Ukur galat dengan acuan sendiri |
| X12 | Tiga provider, media aktif dan monitor 165 Hz | Catat CPU, RAM, handle dan interval present untuk Zenlid dan proses tambahan. Bandingkan B01–B03, sertakan total |

## Skenario 1.6

Gunakan [urutan sintetis](../fixtures/scenarios.json) sebagai input konseptual bagi reducer. Waktu dihitung sejak awal tiap kasus. Pisahkan hasil tes data dari observasi visual pada perangkat. Ulangi prosedur [Desktop lokal](WACOS-CLAUDE.md) untuk versi host yang ditargetkan.
