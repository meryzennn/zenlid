# UX · Anatomi dan perilaku notch

[Beranda](../README.md) · [PRD bagian 4](../PRD-Zenlid.md) · [Uji visual](PENGUJIAN.md)

## Arah visual 1.6

Buka [layar dan ukuran](../DESIGN.md) untuk meninjau komponen dan pratinjau.

Tab Agents menampung kartu sesi Claude, Codex, Antigravity dan omp. Tiap agen punya tanda dan warna sendiri; tanda itu buatan sendiri, bukan logo. Detail untuk selain Claude hanya berisi status dan waktu, karena limit dan token milik akun Claude. Satu tab ini menggantikan tab Claude lama. [Aturan rotasi](ANIMASI-KARTU.md) berlaku di dalam zona kartu, termasuk saat pointer menekan kartu di tengah transisi. [Aturan media](MUSIK-DAN-LIRIK.md) menentukan tampilan sampul, lirik dan fallback. Tiga baris lirik muncul di bawah kontrol setelah diaktifkan. Jeda di bawah 5 detik tidak ditampilkan supaya baris berikutnya terlihat. Baris yang sedang dinyanyikan ada di tengah dan warnanya mengikuti kata dari kiri ke kanan. Lagu tanpa waktu per kata memakai laju rata. Tanpa animasi Windows, seluruh baris langsung terang. Pemutar yang tidak memberi durasi dalam 8 detik ditulis `No lyrics for this source`. dan klik baris lain memindah lagu ke sana. Tanpa waktu, roda mouse menggulir lirik. Notch tertutup kembali ke judul saat jeda. Ikon gelembung kutipan di kanan judul menyalakan atau mematikan lirik, sama dengan **Show lyrics** di Settings.

## Satu arah visual

Dari referensi yang dikirim, ambil tiga gagasan. Notch menyatu dengan tepi layar, informasi Claude ringkas dalam empat kolom, dan navigasi panel selalu di bawah. Mockup putih menjelaskan urutan interaksi. Ikuti PRD 1.6 untuk penempatan tab. Gunakan cincin orisinal Zenlid sebagai penanda aktivitas.

| Keadaan | Ukuran DIP | Isi dan tindakan utama |
| --- | --- | --- |
| Tertutup | Grid 220 × 32 saat idle, 440 × 32 saat aktif, radius bawah 14 | Jam dan status saat idle; dua zona saat aktif. Hover 200 ms atau klik |
| Kabar | 480 × minimal 72, radius bawah 22 | Judul, konteks, nama alat dan petunjuk. Klik badan membuka halaman sumber |
| Terbuka | 540 × tinggi konten hingga 420, radius bawah 22 | Header dan navigasi menetap. Konten tengah bergulir jika perlu |
| Tersembunyi | Tanpa area input | Hentikan gambar. Pertahankan sesi dan deadline |

**Contoh layout pada lebar panel 540 DIP.** Usulan padding kiri dan kanan 18 DIP menyisakan 504 DIP. Empat kolom masing-masing 126 DIP termasuk jarak dalam. Letakkan pemisah di x = 140, 266, 392. Jika teks panjang, singkat format angka terlebih dahulu. Jangan mengecilkan font di bawah 12 DIP. Sediakan nilai lengkap melalui tooltip.

## Penempatan dan target klik

- Gunakan rectangle monitor dalam koordinat desktop fisik. Hitung `scale = dpi / 96 × user_scale / 100`, `left = monitor_left + round((monitor_width - width_px) / 2)`. Hitung `top` dari tepi atas monitor, offset pengguna dan tambahan 6 DIP untuk pill. Mendukung koordinat negatif.
- Kunci anchor tengah atas selama lebar berubah. Radius atas nol dalam mode notch. Mode pill membulatkan semua sudut. Pertahankan batas atas layar saat spring overshoot. Bila panel melampaui ruang monitor, batasi ukuran dan aktifkan scroll internal.
- Tertutup memakai dua area yang tidak bertumpuk. Ukur kartu, status dan indikator jumlah terlebih dahulu. Ruang sisa untuk judul, dengan elipsis di ujung. Dengan tombol utama, klik sisi kiri untuk membuka Music atau sisi kanan untuk membuka Agents. Tombol sekunder di mana saja pada bentuk membuka menu.
- Target ikon minimal 28 × 28 DIP pada layout standar sebagai usulan. Jangan memakai posisi persegi panjang window sebagai satu-satunya hit test. Sudut transparan harus meneruskan klik ke aplikasi di bawah.

## Prioritas konten

| Area | Urutan pemilihan |
| --- | --- |
| Kiri | Audio aktif → timer aktif → alias sesi jika dipilih → jam. Jika audio dan timer aktif, timer menjadi garis bawah |
| Kanan | `Needs you` → kartu aktif dengan meter valid atau durasi → ringkasan idle |
| Panel | Baris izin tertua → header dan konten halaman → navigasi tetap |
| Kabar | Izin → gagal → ambang → selesai → reset. Urutan selain izin merupakan usulan |

Saat izin menunggu, persentase yang tersedia tetap dapat dilihat di panel. Bila tidak ada data agen, pertahankan halaman dengan petunjuk pemulihan jika fitur aktif. Jika modul dimatikan pengguna, sembunyikan tab dan pekerjanya. Bila semua modul mati, sisakan jam dan akses Settings.

## Aturan transisi

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Open: Hover 200 ms atau klik
    Closed --> Notice: Kabar baru
    Notice --> Open: Klik badan
    Notice --> Closed: Selesai atau kedaluwarsa
    Open --> Closed: Keluar 400 ms
    Open --> Notice: Keluar saat izin menunggu
    Open --> Open: Kabar masuk sebagai baris
```

Notch tertutup juga sembunyi setelah 5 menit tanpa aktivitas. Pilihan di Settings: Off, 1, 5 atau 10 menit. Musik yang diputar, sesi yang bekerja, permintaan yang menunggu dan kabar dihitung sebagai aktivitas; pemutar yang dijeda dan mode Pause tidak. Menyentuh notch, membuka panel atau menu mengulang hitungan. Aktivitas baru memunculkan notch dengan bunyi dan kabar seperti biasa. Cara membuka sementara sama dengan saat fullscreen.

Fullscreen pada monitor utama langsung menyembunyikan notch bila opsi aktif. Tahan kursor 200 ms pada jalur setinggi 4 DIP di tengah tepi atas, selebar notch idle, untuk membuka panel tanpa mengubah fokus. Panel sembunyi kembali setelah 400 ms di luar panel dan jalur tersebut. Drag dan menu yang sedang aktif menahan penutupan. Layar mati atau suspend menonaktifkan reveal. Saat kembali, tampilkan izin yang masih relevan. Buang kabar biasa yang kedaluwarsa dan jangan mengulang bunyi lama.

1. Hover mulai ketika pointer masuk bentuk tertutup. Keluar sebelum 200 ms membatalkan pembukaan. Klik langsung membatalkan timer hover dan membuka tujuan klik.
2. Keluar dari panel memulai penundaan 400 ms. Masuk kembali, drag slider atau menu aktif membatalkan hitung mundur. Setelah drag selesai, periksa kembali posisi pointer.
   Perubahan skala atau tata letak layar tidak mengulang hitung mundur selama posisi pointer terhadap bentuk notch masih sama.
3. Kabar biasa kedaluwarsa setelah 6 detik di luar area hover. Kabar izin tidak hilang karena timer biasa. Jangan mempertahankan tombol keputusan setelah permintaan tidak valid.
4. Jendela tidak mengambil fokus. Esc hanya bila ada jalur input lokal yang sah. Uji klik di luar tanpa mencegat klik aplikasi lain. Bila belum andal, gunakan perilaku keluar 400 ms dan catat batasannya.
5. Klik menu sekunder menampilkan `Settings`, `Pause for 1 hour` dan `Quit`. Usulan untuk Pause adalah menghentikan tampilan dan bunyi sementara. Jangan menahan permintaan pada host. Sediakan tindakan Resume yang bisa ditemukan sebelum menerapkannya.

## Panel bersama

| Wilayah | Ketentuan |
| --- | --- |
| Header kiri | Nama halaman. Sisakan ruang untuk jam tanpa tabrakan |
| Header tengah | Cincin Zenlid, tanggal dan jam lokal sesuai Windows |
| Header kanan | Indikator audio ketika aktif, klik untuk Music |
| Konten | Bergeser 200 ms antarhalaman, tombol navigasi tepi dan roda mouse |
| Bawah | Agents, Music, Timer, Shelf, Tasks, System, pemisah, Settings. Tampilkan hanya fitur aktif pada versi itu |

Scroll pada daftar panjang, volume atau slider menang atas perpindahan halaman. Jangan mengalihkan halaman ketika daftar mencapai ujung dalam gestur yang sama. Hover membuka halaman terakhir yang masih tersedia. Perubahan data tidak mereset posisi scroll yang masih valid.

### Isi dan kondisi kosong

| Halaman | Saat tersedia | Saat kosong atau gagal |
| --- | --- | --- |
| Agents › Claude | Sesi dan status, This session, 5-hour limit, Weekly limit, Today, sesi lain dan umur data | `No active session`, `Limits unavailable` atau instruksi login sesuai bukti |
| Music | Sampul 72 DIP, judul, artis, app, timeline dan kontrol yang didukung | `Nothing playing`. Jika hanya ada suara dari pemutar atau browser yang dikenali, tampilkan nama aplikasi tanpa timeline palsu |
| Timer | Focus: ring, fase dan urutan, jumlah hari ini, garis putaran, Pause atau Resume, Skip, Reset. Countdown: ring, sisa waktu, waktu selesai, Pause atau Resume, Reset | Focus: Start, Skip, dan New round bila putaran sudah berjalan. Countdown: `Set a timer`, pilihan 1, 5, 10 dan 30 menit, − dan +, Start. Pilihan mode hanya tampil saat tidak berjalan |
| Shelf | Files dan Clipboard sesuai versi. Item hilang ditandai `Missing`. Panel terbuka sendiri di halaman ini saat file diseret ke notch, dan item yang dipindah keluar hilang dari rak | `Drop files here` dan penjelasan bahwa berkas asli tetap di lokasi awal |
| Tasks | Jumlah selesai hari ini, Add Task dan daftar | `No tasks yet`. Edit nonaktif sampai item dipilih |
| System | Kartu CPU, RAM, GPU dan Disk dengan riwayat 60 detik. Klik kartu GPU atau Disk untuk ganti jika ada lebih dari satu | Sembunyikan penghitung tidak tersedia. Jangan isi 0% fiktif |
| Weather | Suhu, kondisi, tertinggi dan terendah, enam jam ke depan menurut jam setempat, umur data dan sumber. Saat offline data terakhir tetap tampil dengan tanda `Offline` | `Where are you?` atau `Location is off in Windows` dengan tautan ke Settings, `Checking the weather…`, `Weather unavailable` |

### Settings

Gunakan jendela native terpisah dengan sidebar berikon, judul bagian dan kartu yang mengelompokkan baris terkait. General, Display, Tabs, Agents, Claude Code, Other agents, Alerts, Music, Timer, Shelf, System dan Weather ada di atas; About ada di bawah. Halaman Tabs memindah urutan dengan tombol Up dan Down, dan fokus mengikuti tab yang dipindah. Tampilkan hanya kategori yang berfungsi. Pertahankan satuan, nilai, pesan validasi, Reload dan Save. Kartu monitor menjelaskan bahwa Zenlid mengikuti monitor utama; diagram bukan pemilih monitor. Jangan tampilkan badge berbayar atau kontrol dari versi yang belum dibuat.

### Warna, gerak dan aksesibilitas

Gunakan token warna PRD bagian 4.6. Teks penting selalu disertai angka atau label. Sematkan nama aksesibel pada tiap ikon dan state toggle. Jaga keterbacaan saat kontras tinggi dan skala teks berubah. Gunakan font sistem Segoe UI Variable dan angka tabular bila tersedia. Saat animasi Windows mati, ubah geometri langsung, cukup fade 150 ms dan gunakan indikator kerja statis. Uji keyboard melalui Settings tanpa memasang hook keyboard global.

**Skenario review visual** gunakan judul sangat panjang, dua permintaan bersamaan, folder Unicode, perubahan monitor saat panel terbuka dan perubahan kuota dari 69 ke 90. Pastikan angka tidak bergeser, isi lama tidak menimpa isi baru dan aplikasi di bawah tetap menerima input.
