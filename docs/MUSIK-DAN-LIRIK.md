# Musik · Cover Spotify dan lirik tersinkron

**Draf riset 1.6 · 27 Desember 2026 · Tanpa pengambilan lagu, cover atau lirik asli**

## 1. Keputusan untuk Zenlid

| Kebutuhan | Pilihan desain | Batas ketersediaan |
| --- | --- | --- |
| Cover saat Spotify aktif di PC | Gunakan thumbnail yang dipublikasikan sesi media Windows | Uji Spotify desktop pada Windows 11. Album art dapat kosong atau terlambat |
| Kontrol, progres, judul dan artis | Gunakan kemampuan sesi media aktif | Integrasi browser dapat hanya mengidentifikasi browser. Jangan menebak aplikasi asal |
| Lirik untuk pemutaran Spotify | Tampilkan petunjuk `View lyrics in Spotify`. Buka aplikasi hanya jika tujuan resmi dapat diverifikasi | Tidak ada jaminan lirik untuk setiap lagu. Lirik dari layanan lain di dalam notch Spotify ditahan sampai hak dan ketentuan integrasi jelas |
| Lirik dalam Zenlid | Utamakan LRC milik pengguna untuk pemutar dan materi yang diizinkan. Tinjau layanan berlisensi untuk penggunaan lebih luas | Jangan menawarkan sinkronisasi eksternal untuk sesi yang belum memenuhi syarat |
| Kandidat layanan metadata lirik | LRCLIB dapat diteliti untuk materi dan integrasi yang mengizinkannya | Akses endpoint dan hak menampilkan atau menyimpan lirik adalah pertanyaan berbeda |

**Jawaban untuk skenario utama.** Saat Spotify desktop bermain dan Codex serta Claude bekerja, pertahankan cover beserta informasi lagu di kiri. Hanya kartu di kanan yang bergerak. Saat Music terbuka, cover membesar, progres tetap mengikuti player dan izin agen datang sebagai baris atas. Jika pengguna ingin membaca lirik Spotify, arahkan ke fitur resmi sampai integrasi lirik di dalam Zenlid mendapat dasar yang jelas.

## 2. Jalur lokal melalui Windows

[Session Manager](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager) menyediakan daftar dan sesi yang dipilih sistem. [Objek sesi](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssession) menyediakan metadata, kontrol, perubahan playback dan timeline. [Thumbnail](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmediaproperties.thumbnail) adalah referensi stream gambar, sehingga Zenlid tidak harus mencari gambar melalui web.

1. Minta akses ke Session Manager. Verifikasi kebutuhan `globalMediaControl` untuk bentuk distribusi aktual. Bila gagal, tampilkan `Media unavailable` dan tetap jalankan Agents.
2. Hormati pilihan pemutar manual yang masih valid. Jika tidak ada, pilih sesi Playing yang dipilih Windows, lalu sesi Playing terakhir yang relevan. Pertahankan pemutar saat lagu dijeda selama tidak ada pengganti aktif. `SourceAppUserModelId` adalah petunjuk aplikasi, bukan ID unik tab.
3. Pantau `SessionsChanged` dan `CurrentSessionChanged`. Lepas listener lama sebelum berpindah. Pantau `MediaPropertiesChanged`, `PlaybackInfoChanged` dan `TimelinePropertiesChanged` pada sesi terpilih.
4. Ambil metadata via `TryGetMediaPropertiesAsync`. Bentuk identitas lokal sementara dari instance sesi, nomor generasi, judul, artis, album dan durasi jika diketahui. Perubahan kecil durasi saja tidak selalu berarti lagu baru. Jangan menuliskannya ke log.
5. Baca stream thumbnail secara asinkron, batasi ukuran dan dimensi sebelum alokasi besar. [Windows Imaging Component](https://learn.microsoft.com/en-us/windows/win32/wic/-wic-about-windows-imaging-codec) menjadi kandidat decoder. Turunkan resolusi untuk target DIP × DPI yang sedang dipakai. Serahkan hasil ke renderer pada thread UI.
6. Terima hasil hanya bila sesi dan generasi masih identik. Pada perubahan lagu nyata, lepaskan teks lirik, progres lama dan sampul lama segera. Tampilkan ikon musik selama menunggu. Jika host sementara memberikan gambar lama bersama judul baru, lakukan satu pembacaan ulang terbatas sebelum mempercayai gambar yang meragukan. Sampul sama bisa sah pada dua lagu satu album.
7. Jika hasil kosong, rusak atau terlalu besar, pertahankan ikon. Jangan mencari cover alternatif di web. Batalkan semua pekerjaan lama ketika sumber ditutup. Pengujian v0.1 tidak memerlukan Spotify Web API atau kredensial Spotify.

### Tata letak dan biaya

Sampul kecil 22 × 22 DIP, panel 72 × 72 DIP. Tampilkan keseluruhan bidang dengan rasio asli. Jangan menaruh teks, ikon Zenlid atau kontrol di atas cover. Pertahankan gambar statis saat agen berganti. Saat lagu berubah, usulan fade masuk 120 ms jika gerak diizinkan. Peralihan tidak boleh menyiratkan cover lama milik lagu baru.

Pada 150%, gambar 72 DIP menjadi 108 × 108 piksel. Satu bitmap BGRA 8 bit per kanal membutuhkan 46.656 byte untuk piksel sebelum padding dan resource tambahan. RAM proses perlu diukur terpisah. Gunakan satu bitmap bersama untuk dua ukuran jika memungkinkan, ditambah satu buffer sementara ketika memuat. Jangan menyimpan album art permanen secara bawaan.

## 3. Batas Spotify dan sumber lirik

**Keputusan pemilik (K35).** Lirik LRCLIB juga berlaku untuk Spotify dan browser. Bagian ini tetap mencatat risiko yang perlu ditinjau sebelum distribusi luas.

[Spotify Developer Policy](https://developer.spotify.com/policy) berlaku untuk penggunaan Spotify Platform. Bagian II.4 membahas atribusi dan tautan konten. Bagian III.5 membatasi integrasi dengan konten layanan lain termasuk lirik. Bagian III.6 membahas sinkronisasi dengan media visual. [Panduan desain](https://developer.spotify.com/documentation/design) menjelaskan integritas artwork dan identitas sumber. Tinjau seluruh ketentuan sebelum menambahkan SDK atau Web API. Pemisahan jalur Windows hanya menjelaskan asal teknis data. Itu tidak memberi izin otomatis untuk penggunaan konten.

[Dukungan Spotify](https://support.spotify.com/us/article/lyrics/) menjelaskan lirik di aplikasi Spotify dan variasi ketersediaan. Referensi publik yang ditinjau belum menetapkan API lirik Spotify untuk Zenlid. Jangan mengakses endpoint internal, cookie, tampilan privat atau rekaman audio. Jangan mengirim metadata Spotify ke LRCLIB untuk mencocokkan lirik. Jika sesi browser tidak dapat dipastikan sumbernya, matikan permintaan lirik eksternal untuk sesi tersebut.

**Kriteria sebelum mengaktifkan lirik Spotify dalam notch.** Pastikan izin untuk model integrasi, hak teks dan sinkronisasi, wilayah, atribusi, cache, penggunaan komersial bila berlaku serta mekanisme pencabutan. Bila salah satu belum jelas, pertahankan petunjuk ke Spotify. Jangan menjanjikan deep link langsung ke halaman lirik tanpa dukungan resmi.

## 4. Mode lirik Zenlid untuk sumber yang memenuhi syarat

**Opsi A, lokal.** Pengguna memilih berkas LRC atau teks yang berhak ditampilkan untuk media lokal yang diizinkan. Kaitkan pilihan dengan identitas rekaman yang dikonfirmasi pengguna. Jangan memindai seluruh disk. Gunakan fixture teks buatan sendiri saat pengujian. Untuk teks tanpa timestamp tampilkan scroll bebas.

**Opsi B, layanan yang disetujui.** [Dokumentasi LRCLIB](https://lrclib.net/docs.txt) menjelaskan pengenalan berdasarkan judul dan artis dengan album serta durasi sebagai penguat. Selisih durasi hingga dua detik membantu pencocokan tetapi tidak menjamin versi benar. Periksa [ketentuan](https://lrclib.net/terms), syarat API yang berlaku dan hak materi sebelum distribusi. Batas cache 20 MB di rancangan lama hanya berlaku bila penyimpanan diizinkan. Tanpa kepastian, gunakan mode lokal.

- Fitur daring harus dimatikan saat pemasangan. Sebelum aktivasi, jelaskan kepada pengguna metadata yang akan meninggalkan perangkat dan penerimanya. Jangan sertakan nama proyek, aplikasi lain, ID agen, lokasi lokal atau data akun.
- Jika diizinkan, cocokkan versi judul asli lebih dulu. Pertahankan pembeda Live, Remix, Acoustic atau versi bahasa. Bila ada lebih dari satu rekaman yang masuk akal, minta pilihan pengguna atau tampilkan `No reliable match`. Jangan mengikat teks ke rekaman yang ambigu.
- Bedakan `syncedLyrics`, `plainLyrics`, `instrumental` dan data kosong. Periksa status serta tipe respons. Hormati `Retry-After` untuk 429/503. Satu pencarian per generasi yang relevan. Batalkan ketika pengguna berpindah lagu atau menonaktifkan fitur.
- Pengujian cukup menggunakan baris sintetis berlabel A, B dan C pada detik 1, 3 dan 5. Jangan menyertakan lirik berhak cipta, cuplikan lagu atau data pengguna di repo.

### Ketepatan waktu

Baca status, judul dan posisi dari sesi yang baru diminta. Objek sesi lama dan kabarnya bisa tertinggal 10 detik pada sebagian pemutar, jadi kabar hanya memicu pembacaan ulang.

[Timeline Windows](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessiontimelineproperties) menyatakan posisi berlaku pada `LastUpdatedTime`. Gunakan waktu sumber tersebut saat mengukur usia sampel, kemudian jam monoton selama playback. Hindari menghitung latensi dua kali.

| Kejadian | Aturan |
| --- | --- |
| Menerima sampel Playing | Estimasi posisi saat terima dari posisi sumber ditambah umur sampel yang masuk akal dikali laju. Buat anchor monoton baru |
| Playing tanpa event baru | Posisi = anchor + waktu monoton sejak anchor × laju. Batasi pada rentang sah |
| Pause atau Stop | Bekukan posisi atau reset sesuai status host. Batalkan timer perpindahan baris |
| Seek, perubahan laju, resume atau sleep | Buat anchor baru. Setelah seek langsung cari baris yang sesuai, tanpa menggulir semua baris terlewat |
| Timeline hilang, terlalu lama atau tidak valid | Tampilkan teks biasa jika tersedia. Sembunyikan sorotan dan seek ketika tidak dapat dipercaya |
| LRC offset dan koreksi pengguna | Normalisasi tanda offset sumber sekali. Definisikan koreksi pengguna positif sebagai menunda sorotan. Pilih baris terakhir dengan waktu efektif ≤ posisi |
| Batas timestamp | Sebelum baris pertama tidak ada sorotan. Baris kosong menghapus sorotan. Kelompokkan baris serentak secara stabil |

Contoh uji sintetis, posisi 2,0 detik dilaporkan 0,2 detik lalu dengan kecepatan 1,5×. Estimasi saat diterima ialah 2,3 detik. Setelah 0,6 detik tambahan, posisi menjadi 3,2 detik. Baris pada detik 3 aktif. Dengan koreksi +0,5 detik baris itu baru aktif pada 3,5 detik. Saat pause posisi tidak berubah.

### Presentasi

Pilih tiga atau tujuh baris di **Settings › Music**. Pilihan tetap berlaku saat lagu berubah. Atur **Default offset (ms)** di halaman yang sama: nilai negatif memajukan sorotan, nilai positif menundanya. Koreksi per rekaman yang sudah tersimpan tetap berlaku. Baris tersinkron bergerak dan memudar saat berganti; awal sorotan tetap mengikuti timestamp tanpa menunggu animasi. Klik baris hanya meminta seek jika pemutar mendukung dan posisi valid. Teks tanpa timestamp tidak punya waktu acuan, jadi tidak dapat disorot atau disinkronkan.

### Perbandingan aplikasi notch · 29 Desember 2026

Dibaca dari dokumentasi masing-masing, tanpa memasang aplikasinya dan tanpa mengambil lirik.

| Aplikasi | Sumber lirik | Tampilan |
| --- | --- | --- |
| [Nusa](https://nusalabs.app/help/) | LRCLIB, untuk semua pemutar di overlay media Windows termasuk Spotify | Tidak dirinci di halaman bantuan |
| [boring.notch](https://github.com/TheBoredTeam/boring.notch) (macOS) | Apple Music, lalu LRCLIB | Baris aktif di panel; [tampilan lirik terpisah](https://github.com/TheBoredTeam/boring.notch/pull/1730) pernah diusulkan |
| [yata](https://github.com/akaneni/yata) | LRCLIB, hanya artis, judul dan durasi yang dikirim, disimpan lokal, dapat dimatikan | Tiga baris di panel, klik baris untuk pindah, satu baris di notch tertutup |
| [Isola](https://github.com/Scriptily/isola-notch) | LRCLIB, hanya bila lagu cocok persis | Baris saat hover, sorot per kata |
| [lyric-notch](https://github.com/Shahmeerdv/lyric-notch) | LRCLIB dari sesi media Windows, khusus Spotify | Baris aktif di notch, tiga baris saat hover |

Pola yang sama: judul, artis dan durasi dibaca dari sesi media Windows tanpa login pemutar, dicocokkan ke LRCLIB, lalu baris LRC mengikuti posisi lagu. LRCLIB meminta `User-Agent` yang menyebut aplikasi, mematuhi `Retry-After`, dan mencocokkan durasi dalam ±2 detik. Aplikasi lain memakai pola ini juga untuk Spotify; itu bukan bukti bahwa ketentuannya mengizinkan.

## 5. Uji tanpa data pribadi

Uji desktop Spotify dan dua tab browser, pergantian A → B → C dengan cover B tiba terakhir, dua lagu satu album, iklan, podcast, offline, pause, seek mundur, kecepatan 1,5×, sleep dan dua monitor berbeda DPI. Pastikan tidak ada permintaan lirik untuk Spotify atau sumber ambigu. Ukur waktu perubahan metadata dan sampul secara terpisah. Target awal judul < 1 detik dan fallback < 2 detik setelah sumber hilang. Catat keterlambatan publikasi oleh pemain. Untuk lirik yang berizin, target selisih sorotan ≤ 200 ms pada sampel yang memiliki acuan valid.

## Pratinjau 1.6

Layar [Music](../design/frames/05-music.svg) menunjukkan artwork orisinal sintetis seolah thumbnail tersedia. [Lirik lokal](../design/frames/06-lyrics.svg) menunjukkan sumber media yang berbeda. Di [prototipe](../design/Zenlid-Prototype-v1.6.html), pilih sumber lalu ikon lirik untuk membandingkan alternatif. Tidak ada integrasi pemutar atau pengambilan konten.
