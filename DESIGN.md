# Zenlid · Panduan desain 1.6

**Windows 11 x64 · 27 Desember 2026 · Antarmuka berbahasa Inggris**

Saat bekerja sambil mendengar musik, mata cukup mengikuti satu area kecil di kanan. Album dan lagu di kiri tidak ikut bergeser. Saat sebuah pekerjaan berhenti untuk meminta izin, posisi, nama aplikasi, dan tindakan yang perlu dilakukan harus langsung terbaca.

[Buka prototipe lokal](design/Zenlid-Prototype-v1.6.html) · [Buka 12 layar SVG](design/Zenlid-UI-v1.6.svg) · [Token JSON](design/tokens.json) · [PRD](PRD-Zenlid.md)

## 1. Tinjau alur dalam satu menit

1. Ekstrak paket. Buka HTML di Edge atau Chrome. Tidak dibutuhkan server, akun, koneksi internet, atau audio. Pindahkan pointer menjauhi notch.
2. Perhatikan pergantian Codex → Claude → Antigravity, atau tekan **Agen berikutnya**. Periksa judul di kiri. Posisi awal huruf pertama harus tetap sama.
3. Pilih **Simulasi izin** ketika kartu sedang bergerak. Nama Claude dan petunjuk `Review in Claude` harus menggantikan rotasi. Tekan **Selesai di Claude** untuk meniru event host yang sudah menerima jawaban. Kedua tombol itu milik alat pratinjau dan tidak memberi keputusan apa pun kepada agen.
4. Buka panel, pilih salah satu baris agen lalu klik kartu depan. Periksa perbedaan data per agen. Coba pin dan tutup panel. Simulasikan permintaan lain. Sesudah notifikasi selesai, kartu pin kembali.
5. Pilih Spotify lalu ikon lirik. Bandingkan dengan Lokal lalu ikon yang sama. Coba menonaktifkan sampul di Settings dan lihat kembali pemutar.

### Batas prototipe

Pemilih layar di luar notch memindahkan adegan secara langsung, termasuk saat simulasi izin. Pin dan sakelar disimpan di memori sampai halaman dimuat ulang. Tombol putar, timer, tugas dan sakelar memperlihatkan perubahan visual pada contoh. Pemutar, grafik serta jam tidak mengambil data PC. Ikon sebelumnya, berikutnya, volume, skip, reset, sidebar dan file drop hanya ilustrasi. Browser tidak meniru fokus, hit test, fullscreen, DPI Windows, deteksi hover untuk membuka panel atau pegas jendela native. Gunakan klik untuk membuka dan tombol tutup atau Esc untuk kembali. Prototipe menggunakan animasi dua tahap sebagai pendekatan visual.

## 2. Layar yang bisa diedit

Impor SVG per layar ke editor vektor seperti Inkscape, Penpot atau Figma. Untuk mengubah teks, pakai editor yang mempertahankan elemen `text`. Beberapa importer mengubah teks menjadi outline. Font acuan adalah Geist untuk teks dan JetBrains Mono untuk jam, persen dan durasi (K44); keduanya ada di `assets/fonts`. Setelah impor periksa kembali lebar teks dan baseline. Board berisi grup `frame-<id>` untuk judul, latar dan layar, serta `screen-<id>` untuk komponen aplikasi. Gambar latar, judul Indonesia dan nomor layar adalah elemen presentasi.

| SVG individual | Ukuran DIP | Yang ditinjau | Tahap |
| --- | --- | --- | --- |
| [01 Tertutup](design/frames/01-closed.svg) | 600 × 38 | Cover, indikator, judul, jam, agen dengan limitnya, dan cuaca. SVG masih memakai lebar 440 tanpa jam | Sudah ada (K38) |
| [02 Izin](design/frames/02-notice.svg) | 480 × 72 | Nama host, alias sesi, alat dan lokasi untuk menjawab | v0.1 pasif |
| [03 Agents](design/frames/03-agents.svg) | 540 × 304 | Pin, satu kartu di depan, dua sesi lain | v0.1 per adapter teruji |
| [04 Detail Claude](design/frames/04-detail.svg) | 540 × 304 | Token sesi, limit akun, reset dan estimasi hari ini | v0.1 bersyarat |
| [05 Music](design/frames/05-music.svg) | 540 × 280 | Contoh cover, identitas pemutar, timeline, kontrol | v0.1 |
| [06 Lirik](design/frames/06-lyrics.svg) | 540 × 280 | Tiga baris, sorot baris aktif, materi lokal | v0.5 |
| [07 Timer](design/frames/07-timer.svg) | 540 × 262 | Pilihan Focus, Stopwatch dan Timer, angka titik 5 × 7, tombol bulat dengan cincin progres, garis sesi dan pilihan menit. SVG masih memakai tata letak lama | Sudah ada (K28, K31, K38) |
| [08 Shelf](design/frames/08-shelf.svg) | 540 × 262 | Area lepas file dan penjelasan lokasi asli. Saat terisi: lima item per layar, Clear all dan penanda gulir | Sudah ada (K29) |
| [09 Tasks](design/frames/09-tasks.svg) | 540 × 282 | Penghitung selesai hari ini dan centang tugas | v1.0 |
| [10 System](design/frames/10-system.svg) | 540 × 326 | CPU, memori, GPU dan disk seluruh PC sebagai cincin dan grafik berwarna sendiri, lalu jaringan dan lama PC menyala. Ikon tukar menandai kartu yang bisa diklik | Sudah ada (K30) |
| Weather, tanpa SVG | 540 × 340 | Gradasi warna langit dengan hujan, salju, bintang, kabut atau debu cahaya yang bergerak, gambar kondisi, suhu besar, tiga rincian, enam jam dengan kurva suhu. 7 days memakai batang rentang suhu. Pilihan Today, Tomorrow dan 7 days. Sumber data ada di Settings | Sudah ada (K33, K38) |
| [11 Settings](design/frames/11-settings.svg) | 560 × 346 | Implementasi native 652 × 552 DIP dengan navigasi Win32, kartu pengaturan, dan pratinjau outline di Display | v0.1, hanya fitur tersedia |
| [12 Tanpa sesi](design/frames/12-empty.svg) | 540 × 234 | Keadaan terhubung sambil menunggu pekerjaan | v0.1 |

## 3. Komponen dan batas ukuran

| Komponen | Spesifikasi | Saat ruang terbatas |
| --- | --- | --- |
| Bentuk | Rata atas, bahu melengkung keluar 10, radius bawah 14 tertutup dan 22 terbuka. Mode pill turun 6 DIP | Kunci titik tengah atas monitor. Jangan pindah antar-monitor tanpa sebab |
| Notch hingga 600 × 38 | Jam berdiri di antara dua sisi, bukan di tengah layar. Media, timer, atau tanggal/nama proyek di kiri. Di kanan, rata tepi: ikon agen, nama, jendela dan persen berurutan rapat (`Claude 5h 12%`), lalu garis pemisah dan cuaca. Ikon agen 14,5 dengan ring radius 9, yang hanya ada saat agen bekerja. Tanpa sesi, kanan memuat cuaca atau `Idle`. Beberapa sesi memakai tumpukan kartu, dan cuaca tetap di kanannya. Isi dipilih di Settings › Display. Tiap sisi hanya selebar isinya dengan jarak 11 ke garis pemisah (K47). Judul lagu mendapat 130 DIP lalu elipsis, atau pilihan lain di Appearance; lirik selalu 172. Saat isi berganti, jam dan sisi kanan meluncur ke tempat barunya dalam 320 ms bersama tepi | Saat idle: tanggal, jam, lalu suhu atau status, sekitar 264. Minimal 140 × 34 memuat jam dan ring saat agen bekerja. Nama agen hilang lebih dulu jika tidak muat bersama cuaca, karena ikonnya cukup. Judul lagu dipotong |
| Stack | Tiga lapis maksimum. Kartu 176 × 22 tertutup atau 504 × 82 di panel. Bidang belakang tidak memuat teks | Lebih dari tiga sesi tetap punya daftar langsung. Tampilkan indeks stabil dan total |
| Panel | Lebar 540, tinggi mengikuti isi sampai 420, padding utama 18. Empat kolom selebar 126 | Gunakan format ringkas dan tooltip. Pada skala teks tinggi, susun ulang 2 × 2 dan izinkan scroll isi |
| Transport | Cover 22 dan 72, objek utuh tanpa elemen menumpuk, target pointer minimal 28 × 28 | Ikon generik saat thumbnail belum siap. Hilangkan kontrol yang tidak didukung |
| Tab bawah | Tinggi wadah 36. Agents, Music, Timer, Shelf, Tasks, System, pemisah, Settings | Hanya tab tersedia. Jaga Settings dapat diakses |
| Izin | Nama layanan dan kebutuhan di baris 1, alias dan alat di baris 2, tindakan di kanan | Tambah tinggi bila perlu. Jangan tampilkan argumen sensitif |

Ukuran pada grid desain memakai DIP. Tampilan live memakai 80% dari grid pada ukuran notch 100%; ukuran bawaan 125% menampilkan grid penuh. DPI Windows tetap diterapkan terpisah. Saat tidak ada pemutar atau sesi aktif, gunakan grid 220 × 32 untuk jam dan status ringkas. Ukur glyph sebelum menetapkan elipsis. Jendela Settings punya fokus, notch tetap pasif. Angka biaya berawalan ≈ hanya ilustrasi estimasi tarif API. Persen berarti terpakai, jumlah tersisa berlabel `left`. Ketika suatu meter tak didukung, gunakan `—` dengan alasan atau hilangkan kolom yang tidak relevan.

## 4. Gaya, status dan aksesibilitas

| Peran | Token atau nilai | Aturan |
| --- | --- | --- |
| Latar / kartu / seleksi | `#000000` / `#171719` / `#2B2B2B` | Tanpa blur permukaan desktop. Garis 1 DIP hanya pada pemisah yang perlu |
| Outline notch | `#77777D` | Garis 1 DIP, mati oleh pengguna bila tidak diperlukan; warna sistem menang saat kontras tinggi |
| Teks utama / pendukung | `#FFFFFF` / `#A3A3A3` | Isi 12–14, judul 16–20 semibold, angka utama 18–36, angka tabular |
| Agen | Codex `#89C7FF`, Claude `#FF9F45`, Antigravity `#C29DFF` | Ikon geometris orisinal. Nama aplikasi tetap ditampilkan |
| Perhatian / gagal | `#FF9F45` atau aksen pilihan (`#5AA9FF`, `#5FD38A`, `#FF7AB2`, `#A78BFA`, `#D8DBE2`) / `#FF5A4F` | Label `Needs you` atau `Failed` tetap terbaca tanpa warna |
| Musik / timer / shelf | `#FF6B8A` / `#9B7BFF` / `#FFC24B` | Aksen untuk tab aktif dan kontrol terkait |
| Tasks / sistem | `#5FD38A` / `#4FD1C5` | Grafik disertai angka dan satuan |

Urutan tab keyboard mengikuti pembacaan visual. Sediakan nama kontrol, state pin dan sakelar untuk UI Automation, indikator fokus dan jalur yang bisa digunakan dari Settings. Uji kontras teks biasa ≥ 4,5:1 dan kontrol penting ≥ 3:1. Warna sistem mengalahkan palet saat mode kontras tinggi. Hindari pengumuman pembaca layar pada rotasi periodik.

## 5. Perilaku kritis untuk implementasi

- **Prioritas** disembunyikan saat aplikasi dimaksimalkan atau fullscreen kecuali dibuka sementara lewat hover di tengah tepi atas. Saat tersembunyi karena idle atau aplikasi dimaksimalkan, notifikasi membuka notch selama 10 detik sebelum animasi tutup. Fullscreen, termasuk game borderless, tidak dibuka oleh notifikasi. Permintaan tertua mendahului pin, pilihan pengguna, rotasi dan jam. Perubahan visibilitas tidak menolak atau menyetujui permintaan.
- **Gerak** baca 4 detik penuh, transisi 320 ms. Kartu depan turun, mengecil dan memudar. Tukar urutan saat teks hilang di sekitar 144 ms. Kartu berikutnya naik. Lihat [spesifikasi gerak](docs/ANIMASI-KARTU.md).
- **Tombol `Limits`** berada di header Agents, 80 × 25 di x 392–472, dan berganti menjadi `Sessions` saat daftar kuota terbuka. Tanpa sesi, daftar kuota tampil sendiri tanpa tombol.
- **Saat panel terbuka** hentikan rotasi. Kabar masuk berada di atas isi tanpa mengganti halaman pilihan. Gerak bentuk memakai pegas 0,42/0,74 saat membesar dan 0,42/0,88 saat mengecil, berbeda dari gerak kartu. Berakhirnya sumber aktif mengecilkan notch ke lebar isi yang tersisa dengan pegas yang sama. Sebelum disembunyikan, notch menyusut ke bentuk tertutup lalu masuk ke tepi atas. Saat aplikasi mulai menutupi layar, notch bertahan 0,5 detik, lalu maskot 128 × 58 muncul, memejamkan mata, dan notch masuk ke tepi atas 1,6 detik kemudian (K48). Tanpa maskot jedanya 1,2 detik. Notifikasi yang membuka notch di atas aplikasi dimaksimalkan tetap hilang seketika saat masuk fullscreen. Saat muncul lagi, notch tumbuh dari tepi atas dengan pegas membesar. Buka hover 200 ms, tutup setelah keluar 400 ms. Settings memudar masuk sambil naik 22 DIP dalam 260 ms dan memudar keluar dalam 140 ms; isi halaman naik 12 DIP sambil memudar masuk selama 170 ms sebagai satu gambar, supaya semua kontrol bergerak bersamaan. Nonaktifkan gerak otomatis bila Windows meminta pengurangan gerak.
- **Outline notch** memakai garis 1 DIP `#77777D`, bawaan aktif, dan dapat dimatikan di Display. Renderer menggambar kontur dengan posisi pecahan piksel selama transisi. Region input tetap mengikuti bentuk dan memberi ruang untuk antialiasing tepi. Renderer tidak membaca wallpaper; mode kontras tinggi selalu memakai warna teks sistem.
- **Saat sumber terputus** hapus tindakan lama, tunjukkan `Check host` untuk permintaan tak terkonfirmasi. Bedakan `Not connected` dari `No active sessions`. Status tanpa meter tetap berguna.
- **Kontrol musik** menempatkan ikon dan slider volume sebelum Shuffle, sejajar dengan transport dan Lyrics. Slider muncul saat hover dan tetap tampil saat diseret hingga 0% atau 100%. Panel menyisakan ruang baris hanya saat lirik tersedia; offset diatur di Settings → Music. Lirik tersinkron kembali mengikuti baris aktif 5 detik setelah scroll terakhir. Lirik tanpa timestamp tidak otomatis bergeser.
- **Saat musik berganti** kosongkan sampul, lirik dan progres lama. Abaikan hasil asinkron dari generasi sebelumnya. Jangan mencari pengganti cover di internet. [Rincian media](docs/MUSIK-DAN-LIRIK.md).

## 6. Uji sebelum menyetujui desain

Jalankan [skenario sintetis](fixtures/scenarios.json) dan [X01–X12](docs/PENGUJIAN.md). Uji 100, 125 dan 150%, monitor 60, 100 dan 165 Hz, 0/1/3/10 sesi, judul panjang, klik di tengah transisi, dua permintaan bersamaan dan cover rusak. Posisi media selama 20 rotasi harus bergeser 0 DIP akibat pergantian agen. Pastikan tidak ada animasi sisa saat diam. Gunakan [protokol performa](docs/PERFORMA.md) hanya pada build Windows.
