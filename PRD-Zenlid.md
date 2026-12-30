# Zenlid · PRD dan spesifikasi implementasi

**Draf 1.6 · Windows 11 x64 · Pengembangan v0.1 aktif · Pembuktian Fase 0 berlanjut**

Zenlid adalah notch untuk memantau beberapa agen coding sambil tetap melihat media yang sedang diputar. Musik berada di kiri. Kartu sesi aktif bergantian di kanan. Saat satu sesi memerlukan keputusan, Zenlid mendahulukannya tanpa berpindah aplikasi.

**Contoh alur.** Cover Spotify muncul di kiri bila tersedia. Codex CLI, Claude Code dan Antigravity berjalan bersamaan. Setiap empat detik kartu depan mundur dan kartu berikutnya maju selama 320 ms. Claude meminta izin. Rotasi berhenti dan `Claude · Needs you` muncul. Pengguna menjawab di Claude. Setelah statusnya terkonfirmasi, antrean berjalan lagi. Durasi adalah usulan pengujian.

**Perubahan sejak 1.4.** Tab Claude berkembang menjadi Agents. Riset Codex dipercepat, Antigravity ditambahkan dan fitur per host dipisahkan. Album art berasal dari Windows bila tersedia. Lirik tersinkron dirancang untuk sumber yang mengizinkan. Integrasi Spotify dengan lirik pihak ketiga tetap ditahan.

**Peta riset.** Baca [perbandingan agen](docs/RISET-AGEN.md), [gerak kartu](docs/ANIMASI-KARTU.md) dan [musik dan lirik](docs/MUSIK-DAN-LIRIK.md). **[UJI]** memerlukan pengukuran. **[USUL]** menunggu keputusan produk. Hanya [temuan](docs/temuan.md) yang menyatakan hasil aktual. Petunjuk implementasi berlaku ketika fase pengembangan diizinkan secara terpisah.

## Ringkasan keputusan 1.6

Buka [panduan desain](DESIGN.md), [12 layar vektor](design/Zenlid-UI-v1.6.svg) dan [prototipe offline](design/Zenlid-Prototype-v1.6.html). Animasi dan seluruh data di pratinjau bersifat sintetis. Versi 1.6 adalah revisi dokumen. Rilis pertama aplikasi yang direncanakan tetap v0.1.

| Prioritas | Nilai utama | Syarat penerimaan |
| --- | --- | --- |
| Pembuktian | Tahu kapan agen bekerja dan perlu diperiksa, tanpa kehilangan fokus | Uji host lokal, latensi kabar, klik tembus, perubahan DPI, kelancaran dan baseline RAM |
| v0.1 | Satu tempat untuk sesi, kuota yang tersedia dan media | Kartu yang tepat, sumber data terpisah, sampul tidak usang. Izin dijawab di aplikasi asal |
| v0.5 | Lirik lokal berizin, fokus, rak file dan sistem | Sumber media dan waktu cocok, kontrol sesuai kemampuan host, biaya latar terukur |
| v1.0 | Fitur lanjutan dan distribusi | Uji per perangkat, update dan uninstall bersih, tinjauan privasi dan lisensi |

[Analisis WacOS dan Claude Desktop](docs/WACOS-CLAUDE.md) menjelaskan batas status lokal, log token dan meter akun. Target optimasi tertinggi adalah **≤ 15 MB saat diam** dengan proses tambahan ikut dihitung. Ambang lulus awal dipertahankan terpisah di bagian 9. Tidak ada klaim benchmark Zenlid atau Nusa.

## 0. Cara memakai dokumen ini

Berlaku untuk kontributor manusia, Claude Code, dan Codex. Panduan kerja ada di [AGENTS.md](AGENTS.md).

1. Kerjakan per fase (bagian 13). Pemilik menyetujui pengembangan A1–A7 bersamaan dengan pembuktian Fase 0 (K21). Sebelum rilis atau pengembangan fase berikutnya, buktikan syarat keluar dan tunggu persetujuan pemilik.
2. Mulai dari Fase 0 untuk membuktikan asumsi utama. Kalau hasilnya berbeda dari asumsi di sini, laporkan dulu sebelum mengubah arah.
3. Tulis semuanya dari nol. Jangan menyalin kode, aset, atau ikon dari WacOS, Nusa, Nutch, atau app notch lain.
4. Hal bertanda **[UJI]** belum terbukti. Buktikan di mesin asli dan catat hasilnya di `docs/temuan.md`.
5. Jangan menambah dependensi, fitur, atau file di luar yang diminta tanpa bertanya.
6. Jangan mengaktifkan integrasi atau mengubah profil asli agen mana pun untuk riset. Jangan mengubah `~/.claude/settings.json` asli saat pengembangan. Pakai folder uji lewat `CLAUDE_CONFIG_DIR`.
7. Teks antarmuka dalam bahasa Inggris. Komentar kode dan nama identifier juga bahasa Inggris.

---

## 1. Produk

### Masalah

Pengguna yang menjalankan beberapa agen kehilangan konteks tentang pekerjaan mana yang masih berjalan, menunggu keputusan, atau mendekati batas akun. Berpindah jendela untuk memeriksa status mengganggu fokus.

### Pengguna

Developer Windows yang memakai satu atau beberapa agen coding di terminal, desktop atau IDE, sering sambil mendengarkan musik.

### Tujuan versi 1.0

| Tujuan | Ukuran berhasil |
| --- | --- |
| Pemakaian terbaca dalam satu lirikan | Jendela dan persen terpakai sesuai sumber kartu. Gunakan label sisa jika satuannya berupa jumlah tersisa |
| Waktu reset jelas | Hitung mundur dan jam reset untuk 5 jam dan mingguan |
| Sesi paralel terbaca | Tiga sesi aktif bergantian tanpa menggeser musik. Permintaan tertua langsung didahulukan |
| Cover dan lirik akurat | Tidak ada cover lagu lama setelah hasil baru dikonfirmasi. Sinkronisasi hanya untuk sumber sah dengan timeline valid |
| Pemberitahuan izin cepat | Saat notch terlihat, kabar tampil < 1 detik sejak helper menerima setiap `PermissionRequest` yang didukung. Ukur jeda sejak dialog host secara terpisah |
| Ringan | Target optimasi diam ≤ 15 MB dan CPU < 0,1% untuk total tambahan. Batas lulus awal proses utama < 30 MB dan < 0,5% |
| Aman dipasang | Tanpa hak admin, tanpa membaca token login, bisa dicopot bersih |

### Di luar cakupan

- Pengganti shell Windows seperti menu bar, Dock, atau Finder.
- Akun, server sendiri, telemetri.
- macOS dan Linux.
- Obrolan AI di dalam notch.

---

## 2. Keputusan desain dan hipotesis awal

| Hal | Keputusan |
| --- | --- |
| Nama | Zenlid. Ditulis `zenlid` untuk repo, program, dan crate |
| Asal kode | Dari nol, tanpa fork |
| Bahasa dan stack | Rust, crate `windows`, Direct2D, DirectWrite, DirectComposition |
| Sistem | Windows 11 64-bit, pasang per pengguna |
| Sumber limit utama Claude | Kandidat utama [UJI] berupa laporan terstruktur dari `/usage` lewat CLI resmi milik pengguna |
| Sumber limit cadangan Claude | Status line, hanya kalau pengguna menyalakannya |
| Status sesi | Adapter per host untuk hook resmi atau event yang didukung, menuju named pipe lokal |
| Kredensial seluruh penyedia | Tidak pernah dibaca, disimpan, atau dikirim |
| Notch tertutup | Kiri media dan cover, kanan kartu agen. Kedua bagian bergerak independen |
| Pengaturan | Program terpisah, `zenlid-settings.exe` |
| Evaluasi renderer | Uji Direct2D software dan UpdateLayeredWindow bila target meleset. Pertahankan overlay Rust native tanpa WebView |

---

## 3. Dukungan agen dan lingkungan

**Satu kartu per sesi induk.** Identitas aplikasi agen terpisah dari model. Gabungkan dua tampilan hanya jika ada bukti sesi dan konteks yang sama. Subagent berada di dalam kartu induk. Kegagalan pembacaan kuota tidak menutup status sesi.

| Prioritas riset | Sinyal aktivitas | Data kuota |
| --- | --- | --- |
| Claude Code CLI dan Desktop lokal | Hooks dan uji kesesuaian Desktop | `/usage` bersyarat atau status line opsional |
| Codex CLI dan Desktop lokal | Hook yang ditinjau pengguna. Uji per build | App Server `account/rateLimits/read`, jendela mengikuti sumber |
| Antigravity App, CLI dan IDE | Hook native, termasuk `Stop.fullyIdle` | `agy usage --json` pada akun yang didukung, per grup model |
| Gemini CLI dan GitHub Copilot CLI | Kandidat perluasan melalui event resmi | Hanya status sampai ada sumber yang sesuai |
| Agen lain | Uji dukungan hook portabel atau antarmuka resmi | Jangan memperkirakan kuota dari aktivitas |

Semua baris adalah target riset. Tampilkan kemampuan yang benar-benar siap untuk host tersebut. Tanpa event tepercaya, gunakan `Not connected`. Jangan menganggap sesi web, WSL, SSH atau cloud otomatis terlihat.

### 3.1 Detail Claude per lingkungan

Pisahkan **kuota akun** dari **aktivitas lokal**. Angka kuota berasal dari akun aktif sumber data. Angka itu tidak membuktikan bahwa sesi tertentu menghabiskan kuota tersebut.

| Lingkungan | Kuota yang bisa ditampilkan | Status sesi | Token lokal |
| --- | --- | --- | --- |
| Terminal Windows | Laporan CLI yang memenuhi syarat atau status line aktif | Hooks [UJI] | JSONL [UJI] |
| Desktop, Code lokal | Laporan CLI jika akun dan paket sesuai [UJI] | Hooks Desktop [UJI] | Jika format dan folder cocok [UJI] |
| Desktop, chat biasa | Hanya angka akun dari sumber yang tersedia | Tidak | Tidak |
| Cloud atau SSH | Hanya angka akun dari sumber yang tersedia | Di luar lingkup | Di luar lingkup |
| WSL2 | Tidak mengasumsikan akun yang sama | Belum diputuskan | Belum diputuskan |

Desktop dan CLI diuji terpisah, lalu bersamaan. Verifikasi versi runtime, direktori konfigurasi aktif dan kesesuaian akun secara manual tanpa merekam identitas. Jangan menyimpulkan asal sesi dari folder kerja. Jika asal tidak jelas, gunakan `unknown`.

Kalau CLI tidak tersedia, status sesi lokal tetap boleh tampil bila hook terbukti bekerja. Tampilkan `5h --` dan `Install Claude Code CLI to see limits` dengan [petunjuk resmi](https://code.claude.com/docs/en/setup). Jangan memasang komponen otomatis.

## 4. Tampilan dan perilaku

Tabel memakai DIP pada grid desain. Tampilan live pada setelan ukuran 100% memakai 80% dari grid ini. Ukuran bawaan 125% menampilkan grid penuh. Skala Windows tetap diterapkan terpisah.

### 4.1 Bentuk

| Kondisi | Lebar | Tinggi | Radius sudut bawah |
| --- | --- | --- | --- |
| Tersembunyi | 0 | 0 | 0 |
| Tertutup | Mengikuti isi di kedua sisi, sekitar 264 saat diam dan paling lebar 600 ([K47](docs/KEPUTUSAN.md)) | 38 | 16 |
| Tertutup, **Minimal notch** | 140 saat tidak ada musik atau timer | 34 | 14 |
| Kabar | 480 | 72, atau lebih kalau perintahnya panjang | 22 |
| Terbuka | 540 | Ikut isi, maksimal 420 | 22 |

- Gaya `notch`: menempel di tepi atas layar. Kedua sudut atas melengkung keluar 10 DIP ke tepi layar. Ini bawaan.
- Gaya `pill`: turun 6 DIP dari tepi atas, semua sudut membulat.
- Posisi tengah atas monitor terpilih. Jarak dari atas bisa diatur 0 sampai 120.
- Area di luar bentuk harus tembus klik ke jendela di bawahnya.
- Jendela tidak pernah mengambil fokus, tidak ada di taskbar, dan tidak ada di Alt+Tab.

### 4.2 Perpindahan kondisi

| Dari | Ke | Pemicu |
| --- | --- | --- |
| Tertutup | Membesar sedikit | Kursor menyentuh notch. Kembali semula jika kursor pergi |
| Tertutup | Terbuka | Kursor di atas notch selama 200 ms, atau klik |
| Terbuka | Tertutup | Kursor keluar selama 400 ms, klik di luar [UJI], atau Esc jika ada konteks input lokal [UJI] |
| Tertutup | Kabar | Ada kabar baru |
| Kabar | Tertutup | 10 detik tanpa kursor di atasnya. Kabar izin tetap menunggu jawaban meskipun notch tersembunyi lagi |
| Kabar | Terbuka | Klik badan kabar. `View` menutup banner selesai sambil membuka sesi di Agents; hasil `Done` tetap tercatat |
| Apa saja | Tersembunyi | App dimaksimalkan atau layar penuh di monitor yang sama jika pengaturannya aktif. Notch bertahan sebentar, maskot tertidur, lalu notch menutup ke tepi atas sebelum hilang (K48) |
| Tersembunyi | Kabar sementara | Kabar membuka notch selama 10 detik saat idle atau app dimaksimalkan, bukan saat layar penuh atau game borderless |
| Tertutup | Tersembunyi | Tidak ada musik yang diputar, sesi aktif, permintaan atau kabar, dan notch tidak disentuh selama waktu idle pilihan |
| Tersembunyi | Terbuka sementara | Kursor di tengah tepi atas monitor utama selama 200 ms |
| Terbuka sementara | Tersembunyi | Kursor di luar panel dan zona tengah atas selama 400 ms, selama alasan sembunyi masih berlaku |
| Tersembunyi karena idle | Kondisi sesuai aktivitas | Musik diputar, sesi bekerja, atau permintaan dan kabar masuk |
| Tersembunyi | Kondisi sebelumnya | App tidak lagi dimaksimalkan atau layar penuh |

Reveal tidak mengambil fokus atau menangkap input saat tersembunyi. Overlay belum tentu terlihat di layar penuh eksklusif. Jangan menangkap Esc secara global. Jika jendela pasif tidak menerima input tersebut, pertahankan cara tutup lewat pointer. Perilaku detail ada di [spesifikasi UX](docs/UX.md).

Kabar baru tidak menutup panel yang sedang terbuka. Isinya masuk sebagai baris di atas panel.

### 4.3 Isi notch tertutup

| Kondisi | Kiri | Kanan |
| --- | --- | --- |
| Musik dan satu sesi | Cover 22 DIP, indikator dan judul | Nama agen, status atau meter valid |
| Musik dan beberapa sesi | Konten tetap selama rotasi | Kartu depan, dua tepi belakang dan posisi `1/3` |
| Tanpa suara | Timer aktif, alias proyek jika dipilih, lalu jam | Agen aktif dengan durasi |
| Tidak ada pekerjaan | Musik, timer atau jam | Ringkasan provider pilihan yang valid atau `Idle` |
| Sesi menunggu | Konten kiri tetap | `Needs you` dan nama sumber. Rotasi berhenti |
| Kuota tidak dikenal | Seperti sebelumnya | Status dan durasi tanpa angka rekaan |

- Jam menutup sisi kiri di belakang musik, timer atau proyek. Tanpa itu, tanggal dan jam tampil bersama. **Date & time** di Settings mematikannya.
- Persen didahulukan, lalu garis pemisah dan jendelanya: `62% | 5h` menyatakan 62% terpakai. Bedakan jumlah tersisa seperti `12 left` dari persentase. Jangan menggabungkan kuota beberapa layanan.
- Potong judul panjang dengan elipsis. Bila ruang sempit, pertahankan nama agen dan keadaan penting. Klik kiri pada zona media membuka Music. Klik pada zona kartu membuka Agents. Tombol sekunder membuka Settings, Pause for 1 hour atau Quit.
- [USUL] Rotasi otomatis hanya untuk dua sesi aktif atau lebih. Jeda baca 4 detik setelah gerakan selesai, perpindahan 320 ms. Hover, pin, panel terbuka dan permintaan perhatian menghentikan rotasi. Bila animasi Windows mati, gunakan pilihan manual. [Spesifikasi gerak](docs/ANIMASI-KARTU.md) mengatur arah, susunan lapisan dan interupsi.

### 4.4 Panel terbuka

**Rangka yang sama untuk semua halaman**

| Bagian | Isi |
| --- | --- |
| Kepala kiri | Judul halaman |
| Kepala tengah | Cincin Zenlid, tanggal, dan jam, misalnya `Sat 26 Dec` `10:24` |
| Kepala kanan | Equalizer kalau ada suara. Klik membuka halaman Music |
| Tengah | Isi halaman |
| Bawah | Deretan tab, garis pemisah, lalu ikon gir |

- Urutan tab: Agents, Music, Timer, Shelf, Tasks, System. Bisa diubah di pengaturan. Halaman yang fiturnya mati tidak tampil.
- Tab aktif punya latar `surface` dan warnanya sendiri: Agents `#FF9F45`, Music `#FF6B8A`, Timer `#9B7BFF`, Shelf `#FFC24B`, Tasks `#5FD38A`, System `#4FD1C5`.
- Pindah halaman dengan klik tab, roda mouse di atas panel, atau tombol panah di sisi kiri dan kanan. Pindahnya bergeser 200 ms.
- Panel terbuka di halaman terakhir yang dipakai, kecuali dibuka dari sisi Agents atau sisi suara.
- Format jam 12 atau 24 jam mengikuti setelan Windows.

**Halaman Agents**

Header menampilkan jumlah sesi dan tombol `Limits`, yang membuka kuota 5 jam dan mingguan semua agen tersambung, termasuk yang tidak berjalan. Agen tersambung tanpa angka tetap tampil dengan keterangannya. Akun yang dilaporkan Oh My Pi tampil di bawah pemilik kuotanya sebagai `OMP account n`, dan tidak diulang bila agen aslinya sudah menampilkan akun yang sama: reset mingguan berjarak paling jauh 5 menit dan pemakaian paling jauh 5 poin. Lebih dari tujuh baris digulir. Kartu terpilih berisi aplikasi, host bila diketahui, alias proyek, status dan waktu. Daftar stabil menyediakan pemilihan dan pin. Sembunyikan statistik yang tidak didukung. Codex menggunakan bucket masing-masing. Antigravity membedakan kelompok model dan nilai tersisa. Saat Music terbuka, tampilkan kabar tanpa memindahkan halaman.

**Detail untuk kartu Claude Code**

1. Baris sesi: `<nama sesi> · <folder>` di kiri, dan `Working · 4m 00s`, `Needs you`, `Done`, atau `Idle` di kanan.
2. Empat kolom ringkasan sesi dan pemakaian

| Kolom | Baris besar | Baris kecil | Baris aksen |
| --- | --- | --- | --- |
| This session | `4M tok` | `≈ $8.76` | |
| 5-hour limit | `62% used` | `405M · ≈$360` | `resets 1h 35m` |
| Weekly limit | `41% used` | `Tue 07:00` | `resets 2d 21h` |
| Today | `1.0B tok` | `≈ $930` | |

3. Sesi lain: satu baris per sesi, maksimal 5, muncul kalau ada lebih dari satu. Isinya nama, folder, dan status.
4. Kaki: `Updated 2 min ago`, dan `API-price estimate, not your bill` kalau biaya tampil.

Arahkan kursor ke angka token untuk melihat pecahannya: input, output, cache write, cache read.

Batas mingguan per model, kalau ada di laporan, tampil sebagai baris tambahan di bawah kolom.

Isi halaman Music, Timer, Shelf, dan System dijelaskan di bagian 6.

### 4.5 Kabar

| Kabar | Isi | Bunyi | Berapa kali |
| --- | --- | --- | --- |
| Butuh izin | `Needs permission · <folder>` dan nama alat. Ringkasan opsional yang aman, jika tersedia | Ya | Sekali per permintaan yang bisa dibedakan |
| Selesai | `Done · <folder>` dan lama kerja | Ya | Hanya kalau kerja lebih dari 30 detik |
| Gagal | `Stopped · <folder>` dan jenis error | Ya | Setiap kejadian |
| Ambang limit | `5-hour limit at 90%` dan waktu reset | Ya | Sekali per ambang per jendela |
| Limit pulih | `5-hour limit reset` | Ya | Sekali per reset, hanya kalau sebelumnya di atas ambang pertama |

Contoh label `5-hour` hanya untuk jendela lima jam. Gunakan durasi aktual pada meter lain. Ganti folder dengan alias sesi jika nama proyek disembunyikan. Ambang bawaan 70% dan 90%. Loncatan 65% ke 94% memicu satu kabar tertinggi, keduanya dianggap sudah dilewati. Tidak ada kabar reset sebelum ada observasi baru yang valid.

Gunakan `Review in Codex` atau `Review in Claude` sesuai sumber yang terverifikasi. Untuk host lain gunakan `Check host` jika relevan. Keputusan langsung khusus rancangan Claude v0.5. Untuk Claude, hanya `PermissionRequest` yang menjadi dasar target < 1 detik. `Notification.permission_prompt` bisa terlambat sekitar 6 detik. Klasifikasikan sebagai cadangan dan gabungkan dengan kabar yang masih menunggu dari sesi yang sama.

### 4.6 Warna, huruf, dan ikon

| Token | Nilai |
| --- | --- |
| `bg` | `#000000` |
| `surface` | `#2B2B2B` |
| `text` | `#FFFFFF` |
| `text-dim` | `#A3A3A3` |
| `accent` | `#FF9F45` |
| `good` | `#5FD38A` |
| `critical` | `#FF5A4F` |

- Limit: di bawah 70% putih, 70 sampai 89% `accent`, 90% ke atas `critical`. Selalu disertai angka, jadi tidak bergantung pada warna saja.
- Geist untuk teks, JetBrains Mono untuk jam, persen dan durasi supaya angka tidak bergoyang. Ukuran 12, 13, 16.
- Cincin Zenlid: lingkaran abu dengan busur `accent` seperempat putaran dan titik di tengah.

### 4.7 Animasi

- Bentuk memakai pegas teredam: response 0,42 detik dan damping 0,74 saat membesar, 0,42 dan 0,88 saat mengecil ([K38](docs/KEPUTUSAN.md)). Hitung dengan solusi eksak supaya sama di semua refresh rate.
- Target boleh berubah di tengah jalan. Kecepatan saat itu diteruskan, tidak mulai dari nol.
- Transisi bentuk dan kartu mengikuti refresh monitor sampai 240 Hz ([K24](docs/KEPUTUSAN.md)). Tiap transisi selesai dalam kurang dari 0,8 detik.
- Kepala, isi dan navigasi panel muncul berurutan dengan jeda 55 ms.
- Navigasi bawah berupa titik dan terbuka menjadi ikon saat kursor mendekat.
- Cincin berputar satu putaran per 1,6 detik dan digerakkan compositor Windows ([K24](docs/KEPUTUSAN.md)). Panel tidak digambar ulang untuk cincin atau equalizer.
- Kalau tidak ada yang bergerak, tidak ada frame yang digambar.
- Kalau animasi Windows dimatikan, bentuk langsung pindah dan isi hanya memudar 150 ms.

---

## 5. Kontrak integrasi agen

Pisahkan event sesi, meter akun dan statistik per giliran. Lakukan deduplikasi per sumber. Jangan menerapkan format Claude ke Codex, Antigravity atau agen lain. [Kontrak data](docs/KONTRAK-DATA.md) dan [riset integrasi](docs/RISET-AGEN.md) mengatur field serta perilaku tiap host.

**Bagian 5.1 hingga 5.5 khusus Claude Code.**

### 5.1 Limit

Buat satu antarmuka `LimitSource` dengan dua implementasi. Pilih nilai terbaru **per jendela dan cakupan** dalam konteks akun yang sama. Abaikan respons lama yang tiba terlambat. Rincian di [kontrak data](docs/KONTRAK-DATA.md).

**Sumber utama: laporan `/usage`**

Kandidat perintah Fase 0 [UJI]. Jalankan satu kali secara eksplisit sebelum mempertimbangkan penjadwalan. Skema eksperimental SDK tidak menjamin versi CLI pengguna mengeluarkan data yang sama.

```text
claude -p "/usage" --output-format stream-json --verbose --safe-mode --no-session-persistence
```

- `--safe-mode` menonaktifkan kustomisasi pengguna dan mempertahankan mekanisme autentikasi normal. Sebagian konfigurasi terkelola dapat tetap berlaku. Jangan mengganti flag ini diam-diam dengan `--bare`.
- Folder kerja: `%LOCALAPPDATA%\Zenlid\probe`, folder kosong.
- Set `ZENLID_PROBE=1`. Helper hook harus langsung keluar kalau variabel ini ada.
- Buka tanpa jendela konsol. Batas waktu 30 detik, lalu hentikan prosesnya.
- Baca baris JSON satu per satu dan cari pesan `assistant` yang punya `usage_report`.

Skema acuan berikut bersifat eksperimental. Parser harus menerima field yang hilang.

```typescript
usage_report: {
  rate_limits: {
    limits: Array<{
      kind: string;             // "session", "weekly_all", "weekly_scoped"
      group?: string;
      percent: number;          // 0 sampai 100
      resets_at: string | null; // ISO 8601
      scope?: { model?: { display_name: string } | null; surface?: { display_name: string } | null } | null;
      severity: string;         // "normal", "warning", "critical"
      is_active: boolean;
    }> | null;
  } | null;
}
```

| `kind` | Tampil sebagai |
| --- | --- |
| `session` | Limit 5 jam |
| `weekly_all` | Limit mingguan |
| `weekly_scoped` | Batas mingguan sesuai model atau permukaan layanan, memakai `display_name` yang tersedia |
| Lainnya | Jangan petakan ke 5 jam. Tambah penghitung anonim untuk jenis tak dikenal |

Akun perlu memenuhi syarat untuk laporan terstruktur. Jika hanya ada teks atau meter kosong, catat kondisi itu. Jangan mengurai teks lokal dengan regex.

Jadwal setelah Fase 0 lolos, dengan maksimal satu proses aktif dan pemicu bersamaan digabung

- Saat Zenlid mulai.
- Tiap 5 menit kalau ada sesi yang kerja, tiap 30 menit kalau tidak ada.
- 5 detik setelah sesi selesai, minimal berjarak 60 detik dari pengecekan terakhir.
- 30 detik setelah waktu reset lewat.
- Saat tombol refresh ditekan, minimal berjarak 15 detik.
- Kalau gagal, tunggu 1, 2, 4, lalu 15 menit.

**[UJI] di Fase 0:**

- Perintah di atas benar-benar mengembalikan `usage_report` di versi `claude` yang terpasang. Versi lama hanya mengembalikan teks.
- Periksa apakah ada tanda penggunaan model. Bandingkan laporan pemakaian, aktivitas dan penghitung sebelum dan sesudah. Persentase tetap selama 20 percobaan tidak membuktikan biaya nol. Hentikan bila ada indikasi inferensi atau biaya. Lihat prosedur Fase 0.
- Lama jalannya dan RAM sesaatnya.
- Angkanya sama dengan `/usage` di terminal dan cincin usage di app desktop.

**Sumber cadangan: status line**

- Mati secara bawaan. Dinyalakan dari bagian Agents › Claude Code di pengaturan.
- Membaca `rate_limits.five_hour` dan `rate_limits.seven_day`, masing-masing berisi `used_percentage` (0 sampai 100) dan `resets_at` (detik Unix).
- Kedua jendela bersifat opsional dan dapat muncul secara terpisah setelah respons API pertama pada langganan yang didukung. Abaikan `spend_limit` ketika menghitung persen 5 jam atau mingguan.
- Kalau pengguna sudah punya status line, simpan setelan lamanya. Helper meneruskan stdin yang sama ke perintah lama dan mencetak hasilnya tanpa diubah.

**Aturan bersama**

- Simpan limit terakhir ke `limits.json` supaya langsung tampil saat app dibuka lagi.
- Kalau `resets_at` sudah lewat, tampilkan `5h --` dan `checking…` sampai data baru datang [USUL]. Tampilkan 0% hanya jika dilaporkan sumber.
- Data lebih dari 15 menit dibuat redup. Lebih dari 6 jam tampil sebagai `--`.
- Jangan pernah menebak persen dari jumlah token.

### 5.2 Status sesi

Hooks memanggil `zenlid-hook.exe`, dan helper itu mengirim satu pesan ke app lewat named pipe.

| Kejadian hook | Status baru |
| --- | --- |
| `UserPromptSubmit` | `working`, mulai hitung waktu kerja |
| `PreToolUse`, `PostToolUse`, `PostToolUseFailure` | `working`, waktu mulai tidak berubah |
| `PreToolUse` dengan `tool_name` `AskUserQuestion` | `waiting` |
| `PermissionRequest` | `waiting`, simpan nama alat dan ringkasan aman sementara di memori |
| `Notification` jenis `permission_prompt` | `waiting` |
| `Notification` jenis `idle_prompt` | Tidak berubah |
| `Stop` | `done` |
| `StopFailure` | `failed`, simpan `error` |
| `Interrupt` | `idle` |
| `SessionEnd` | Sesi dihapus dari daftar |
| Proses Codex, Antigravity, Oh My Pi, OpenCode, atau Cursor hilang setelah pernah terlihat | Semua sesi agen itu dihapus dari daftar, walau `SessionEnd` tidak terkirim. Dicek tiap 3 detik hanya selama ada sesi |
| Lainnya | Abaikan |

- Kunci sesi adalah `session_id`. Folder diambil dari nama terakhir `cwd`.
- Nama sesi dibaca dari log sesi kalau ada, kalau tidak pakai nama folder.
- Kejadian dengan `agent_id` dipisahkan dari status induk. Jangan menghapus status `waiting` induk hanya karena subagent berjalan. Jangan menandai induk selesai dari event anak. `PermissionRequest` dari subagent tampil sebagai `waiting` di kartu induk sampai subagent itu melanjutkan alat atau mengirim `SubagentStop`.
- `working` tanpa kejadian selama 30 menit berubah jadi `idle`.
- `done` dan `failed` hilang dari notch tertutup setelah 10 menit.
- Urutan tampil: `waiting`, `working`, `failed`, `done`, `idle`. Yang terbaru di atas.

Aturan helper `zenlid-hook.exe event` untuk mode observasi Fase 0 dan v0.1

- Ukuran di bawah 500 KB, selesai di bawah 50 ms, selalu keluar dengan kode 0 dan tanpa mencetak apa pun. Bila data host terlambat atau pipe sibuk, helper boleh menunggu sampai 250 ms agar permintaan izin tidak hilang [USUL].
- Kalau app mati atau pipe tidak ada, langsung keluar. Claude Code tidak boleh melambat atau menampilkan error.
- Kirim hanya: `session_id`, nama kejadian, metadata versi, waktu dan asal. Field tambahan dalam kontrak data hanya jika dibutuhkan. Error berupa kategori. Ringkasan default berupa nama alat.
- Jangan pernah mengirim atau menyimpan isi prompt, isi file, atau hasil alat.

Contoh pesan pipe dalam satu baris JSON UTF-8. Untuk event hook Claude, `at` berisi counter QPC monotonic mentah dari mesin yang sama, bukan waktu Unix. Counter digunakan hanya untuk mengurutkan event proses helper; UI memakai `Instant` lokal untuk durasi. Nilainya tidak disimpan lintas reboot.

```json
{"v":1,"at":123456789,"event":"PermissionRequest","session_id":"abc123","project":"transit-00","tool":"Bash","entrypoint":"unknown"}
```

- Nama pipe: `\\.\pipe\zenlid-<SID pengguna>-<sesi Windows>-<kanal profil>`. ACL hanya untuk pengguna itu, dan koneksi jarak jauh ditolak.
- `entrypoint` diisi dari variabel lingkungan yang membedakan terminal dan desktop, kalau ada. **[UJI]** nama variabelnya.

### 5.3 Token dan estimasi biaya

Baca log sesi di `<folder claude>/projects/<proyek>/<sesi>.jsonl` dan `<sesi>/subagents/*.jsonl`.

- Folder claude adalah `CLAUDE_CONFIG_DIR` kalau ada, kalau tidak `%USERPROFILE%\.claude`.
- Format ini internal dan bisa berubah. Parser harus toleran, dan kegagalan hanya menyembunyikan angka token.
- Ambil baris `type: "assistant"`, lalu `message.id`, `message.model`, `message.usage`, dan `timestamp`. Lewati model `<synthetic>`.
- Satu pesan bisa muncul di beberapa baris. Hitung sekali per `message.id`, pakai baris terakhir.
- Baca dari posisi terakhir, jangan ulang dari awal. Kalau file mengecil, baca ulang.
- Pindai penuh sekali saat mulai, hanya file yang berubah dalam 7 hari. Setelah itu ikuti perubahan folder.
- "Today" dihitung dari tengah malam waktu lokal.
- "This session" adalah sesi yang tampil di kepala panel.
- Token pada kolom 5 jam dihitung dari `resets_at` dikurangi 5 jam. Kalau `resets_at` tidak ada, sembunyikan.

**Biaya**

- Tabel harga di `prices.json`, berisi harga input, output, cache read, dan cache write per model, beserta tanggal dan URL sumbernya.
- Isi dari halaman harga resmi Anthropic saat implementasi. Jangan mengisi dari ingatan.
- Cache write 5 menit dan 1 jam punya harga berbeda. Pakai rincian `cache_creation` kalau ada.
- Model yang tidak ada di tabel: tokennya tetap dihitung, biayanya tidak, dan tanda `+` ditambahkan di belakang angka.

Format angka: `950`, `12.3k`, `4M`, `405M`, `1.0B`. Mulai 999,5 juta, gunakan satuan B dengan satu desimal, misalnya `1.0B`.

### 5.4 Setup integrasi agen

Di **Settings › Agent setup**, pengguna menyetujui **Enable auto setup** sekali. Zenlid menyiapkan hook pasif pada profil lokal Claude Code, Codex, Antigravity, dan Oh My Pi yang terdeteksi. Pemeriksaan diulang saat Zenlid mulai atau saat pengguna memilih **Scan again**. Konfigurasi lama tidak mengaktifkan izin ini lewat migrasi. **Installed** berarti definisi hook ada; bukan bukti agen sedang bekerja. Codex tetap meminta tinjauan `/hooks` dan agen yang sudah terbuka mungkin perlu dimulai ulang. Tidak ada keputusan izin dari notch.

Untuk konfigurasi Claude Code, alur yang sama tersedia lewat `zenlid-hook.exe connect`.

1. Cari profil Claude Code aktif. Kalau `settings.json` tidak ada, buat objek kosong.
2. Baca dan urai. Kalau JSON-nya rusak, berhenti dan tampilkan lokasinya. Jangan menulis apa pun.
3. Salin ke `settings.json.zenlid-backup-<waktu>`. Simpan 3 cadangan terakhir.
4. Tambahkan satu grup hook untuk tiap kejadian di 5.2. Jangan menyentuh hook lain dan jaga urutan kunci.
5. Tulis ke file sementara, lalu ganti secara atomik.
6. Baca ulang dan pastikan isinya benar. Kalau tidak, kembalikan cadangan.

Contoh satu grup di dalam daftar hook untuk sebuah event

```json
{
  "hooks": [
    {
      "type": "command",
      "command": "C:/Users/NAMA/AppData/Local/Programs/Zenlid/zenlid-hook.exe",
      "args": ["event"],
      "timeout": 5
    }
  ]
}
```

- Bentuk dengan `args` menjalankan `.exe` langsung tanpa shell.
- Setup berulang tidak boleh menggandakan entri atau menulis ulang konfigurasi yang sudah sesuai.
- **Remove Zenlid hooks** membatalkan izin setup otomatis dan hanya menghapus hook Zenlid yang cocok dengan definisi pemasangan. Jangan mengganti hook atau status line milik pengguna. Kegagalan satu host tidak menghalangi host lain.
- Uninstaller memakai alur penghapusan sebelum menyingkirkan helper; perilaku uninstaller tetap bagian pengujian distribusi.
- Kejadian yang tidak dikenal oleh versi Claude Code lama tidak boleh merusak setelan. `Interrupt` butuh Claude Code v2.1.335 atau lebih baru, jadi periksa versinya dulu. **[UJI]** perilaku versi lama terhadap nama kejadian yang tidak dikenal.

### 5.5 Izinkan atau tolak dari notch (v0.5)

- Mode keputusan menggunakan handler sinkron terpisah untuk `PermissionRequest`. Jangan mendaftarkan dua handler keputusan. Timeout 5 detik milik mode observasi tidak berlaku. [USUL] Uji batas internal 10 detik dengan timeout hook 15 detik. Batas 25 detik hanya layak dengan timeout host yang lebih panjang dan dialog host yang tetap tersedia.
- Tanpa jawaban, helper keluar dengan kode 0 tanpa output. Alur izin kembali ke host sesuai mode dan kebijakannya. Aktifkan hanya untuk host interaktif dengan alur kembali yang telah diuji.
- Kirim satu jawaban yang sesuai melalui stdout. Kedua contoh berikut saling eksklusif.

```json
{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}
```

```json
{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"deny","message":"Denied from Zenlid"}}}
```

- Hanya untuk permintaan yang dapat ditampilkan utuh dan diverifikasi. Data lengkap tetap sementara di memori. Untuk input ambigu, terpotong, mengandung kontrol tersembunyi atau berpotensi sensitif, arahkan ke host tanpa tombol keputusan. Perintah ditampilkan penuh. Kalau tidak muat, area itu bisa digulir, dan tombol Allow aktif setelah digulir sampai bawah.
- Tombol Allow baru bisa diklik 500 ms setelah kabar muncul, supaya tidak kepencet.
- Tidak ada "allow all", dan tidak ada shortcut global untuk Allow.
- Fitur ini mati secara bawaan.
- **[UJI]** Apakah dialog di terminal dan app desktop tetap tampil selama hook menunggu. Jika dialog tertahan, batasi pengujian hingga 10 detik dan tetap matikan fitur sampai risiko diselesaikan. Batalkan kontrol saat koneksi terputus. Lihat [aturan keamanan](docs/PRIVASI.md).

---

## 6. Fitur lain

Semua bisa dimatikan. Fitur yang mati tidak membuat thread, timer, atau koneksi.

### v0.1

**Musik dan suara PC**

Sumber metadata dan transport adalah kontrol media Windows (`GlobalSystemMediaTransportControlsSessionManager`), jadi berlaku untuk Spotify, YouTube Music, browser, dan app lain yang mendaftar di sana. Tidak perlu login atau API Spotify.

**Halaman Music**

- Sampul 72 × 72 DIP dari properti `Thumbnail` Windows bila tersedia. Pertahankan rasio gambar dan aturan sumber. Kalau app tidak mengirim sampul, pakai ikon app di atas warna polos. Jangan mencari sampul di internet.
- Judul, artis, dan nama app. Yang kepanjangan dipotong dengan elipsis.
- Tombol shuffle, previous, play atau pause, next, dan repeat. Tombol yang tidak didukung app dibuat redup.
- Garis posisi yang bisa diklik dan digeser, dengan waktu berjalan di kiri dan sisa waktu di kanan. Sembunyikan kalau app tidak mendukung.
- Volume per sesi audio melalui Core Audio (`ISimpleAudioVolume`). Jika pemetaan ke app ambigu, nonaktifkan kontrol tersebut. Jangan mengubah volume seluruh PC. Klik ikon untuk bisu, putar roda mouse di atasnya untuk mengubah.
- Kalau lebih dari satu app memutar suara, utamakan yang sedang berbunyi, lalu yang terakhir dipakai. Klik nama app untuk memilih sendiri.

**Aturan data**

- App jarang mengirim posisi. Hitung sendiri dari posisi terakhir, waktu terimanya, dan kecepatan putar, lalu koreksi saat data baru datang.
- Saat identitas lagu berubah, segera kosongkan sampul lama. Hanya hasil yang cocok dengan sesi dan generasi aktif yang boleh muncul. Gunakan ikon bila sampul belum tersedia.
- Kalau tidak ada judul, pakai identitas pemutar atau browser yang memenuhi syarat. Sesi audio tanpa kontrol media hanya menjadi sumber untuk pemutar dan browser yang dikenali. Terminal, mixer audio seperti VoiceMeeter, dan proses lain yang sekadar mengeluarkan bunyi tidak masuk daftar Music.
- Empat batang merupakan visualisasi level puncak dari `IAudioMeterInformation`, tanpa klaim spektrum frekuensi. Suara tidak direkam.

Selesai kalau ganti lagu tampil di bawah 1 detik, dan kontrol yang didukung berfungsi di Spotify desktop serta YouTube Music di browser. App tanpa metadata cukup menampilkan identitas yang tersedia dan indikator suara.

**Monitor dan layar penuh**
- Hanya di monitor utama Windows, tidak ikut kursor (K20). Kalau monitor utama diganti, notch ikut pindah.
- Tahan terhadap monitor dicabut, ganti resolusi, dan skala berbeda per monitor.
- Sembunyi saat ada app layar penuh di monitor yang sama.

### v0.5

**Lirik**

- Dikerjakan lebih awal atas arahan pemilik (K35) dan mati secara bawaan. Sumbernya LRCLIB untuk semua pemutar, termasuk Spotify. [Riset musik dan lirik](docs/MUSIK-DAN-LIRIK.md) menjelaskan batas dan risikonya. LRC lokal belum ada.
- Cocokkan judul, artis, album dan durasi. Toleransi 2 detik tidak membuktikan versi lagu cocok. Lagu tanpa artis atau durasi tidak dicari.
- Coba judul asli lebih dahulu, lalu tanpa album, lalu tanpa catatan unggahan seperti `(Official Video)`. Pertahankan penanda versi rekaman seperti Live, Remix atau Remaster.
- **Settings › Music** menyimpan pilihan tiga atau tujuh baris untuk semua lagu. Di panel Music, baris aktif berada di tengah; baris sekitarnya lebih redup. Opsi terpisah menampilkan kata yang sedang dinyanyikan di notch tertutup; baris panjang dibagi per potongan.
- Perpindahan baris bergeser 250 ms dan pas dengan suara, meleset maksimal 200 ms.
- Klik satu baris untuk loncat ke bagian itu, kalau app mendukung geser posisi.
- **Lyrics timing** di Settings menggeser waktu semua lirik, dengan batas ±5 detik. Koreksi per lagu dari versi sebelumnya tetap dipakai. Zenlid menyimpan koreksi per lagu dengan fingerprint non-kriptografis di pengaturan lokal, bukan nama lagu atau teks lirik. Fingerprint bukan enkripsi dan tidak menyembunyikan lagu yang bisa ditebak.
- Hanya ada lirik biasa: tampilkan sebagai teks yang bisa digulir, tanpa sorotan. Tidak ada: `No lyrics found`. Lagu instrumental: `Instrumental`.
- Teks lirik hanya disimpan di memori untuk 32 lagu terakhir. Uji M03 untuk 10 lagu masih belum ada.
- Kirim hanya judul, artis, album dan durasi.

**Pomodoro dan timer**

| Setelan | Bawaan | Rentang |
| --- | --- | --- |
| Fokus | 25 menit | 5 sampai 120 |
| Istirahat pendek | 5 menit | 1 sampai 30 |
| Istirahat panjang | 15 menit | 5 sampai 60 |
| Sesi sebelum istirahat panjang | 4 | 2 sampai 8 |
| Mulai sesi berikutnya otomatis | Mati | |

- Halaman Timer: fase dan urutan (`Focus · 1 of 4`), waktu besar, tombol Start, Pause, Skip, dan Reset, garis putaran dengan panjang sesuai durasi, total waktu (`2h 10m · 4 sessions`), dan jumlah sesi selesai hari ini.
- Ganti ke mode hitung mundur biasa dengan pilihan 1, 5, 10, dan 30 menit, atau isi sendiri. **Stopwatch** menghitung naik dan tetap benar setelah app dibuka lagi ([K38](docs/KEPUTUSAN.md)).
- Panjang fokus bisa dipilih di notch: 15, 25, 45 atau 60 menit. Pilihan disimpan ke pengaturan.
- Urutan: fokus, istirahat pendek, diulang, lalu istirahat panjang. Reset pertama mengulang fase, Reset kedua dalam 3 detik mengulang putaran.
- Simpan waktu selesai, bukan sisa detik, supaya tetap benar setelah PC tidur atau app dibuka lagi.
- Fase yang habis saat PC tidur dianggap selesai, tapi fase berikutnya tidak mulai sendiri.
- Saat habis: kabar `Focus done · take 5` dengan tombol untuk mulai fase berikutnya, dan bunyi.
- Selama jalan, sisa waktu tampil di kiri notch tertutup kalau tidak ada suara. Kalau ada suara, tampil sebagai garis tipis di tepi bawah notch.
- Catatan penerapan (K31): Reset kedua tidak dibatasi 3 detik. Setelah fase diulang, tombolnya bertuliskan `New round` dan mengulang putaran. Fase berikutnya hanya mulai sendiri jika fase sebelumnya berakhir kurang dari 10 detik lalu dan PC tidak baru bangun dari tidur. Skip tidak menambah hitungan hari ini. Bunyi mengikuti Notification sounds, jadi kunci `timer.sound` tidak dipakai.

**Rak file**

- Saat file diseret ke area 300 x 60 px di tengah atas layar, notch terbuka di halaman Shelf. Lepas file di mana saja di atas panel.
- Isinya maksimal 30 file atau folder, dengan pratinjau gambar atau ikon Windows. Yang baru di depan, dan bisa digulir.
- Seret keluar ke app atau folder lain. Bawaannya menyalin, dan ditahan Shift untuk memindah.
- Klik dua kali membuka file. Menu klik kanan: Open, Show in folder, Copy, Copy path, Remove.
- Ada tombol Clear all, dan setelan untuk menghapus dari rak setelah diseret keluar. Bawaannya tidak dihapus.
- Hanya menyimpan lokasi file. Menghapus dari rak tidak pernah menghapus file aslinya.
- File yang sudah tidak ada tampil redup dengan tulisan `Missing`.
- Isi rak tetap ada setelah app atau PC dinyalakan ulang.
- Tombol `Files` dan `Clipboard` di kepala. `Clipboard` baru muncul di v1.0.
- Selesai kalau bisa menerima dari dan menyeret ke File Explorer, browser, Discord, dan VS Code.
- Catatan penerapan (K29): panel terbuka saat file diseret ke bentuk notch yang terlihat, atau ditahan 200 ms di tengah tepi atas saat notch tersembunyi. Area 300 x 60 px tidak dipantau karena butuh pemantauan mouse global. Lokasi file disimpan di `%LOCALAPPDATA%\Zenlid\shelf.json`.

**Sistem**

| Kartu | Angka utama | Baris kecil | Sumber |
| --- | --- | --- | --- |
| CPU | Persen seluruh prosesor | Jumlah thread | Penghitung PDH `% Processor Utility`, cadangan `GetSystemTimes` |
| RAM | Persen terpakai | `9.4 of 16 GB` | `GlobalMemoryStatusEx` |
| GPU | Persen mesin tersibuk | `VRAM 2.1 of 8 GB` | Penghitung PDH `GPU Engine` dan `GPU Adapter Memory` |
| Disk | Persen ruang terpakai | `R 12 MB/s · W 3 MB/s` | `GetDiskFreeSpaceEx` dan penghitung PDH `PhysicalDisk` |

- Pakai `PdhAddEnglishCounter` supaya jalan di Windows bahasa apa pun.
- Ambil angka tiap 1 detik, hanya saat halaman System terlihat. Riwayat 60 detik tampil sebagai grafik kecil di tiap kartu.
- Drive yang tampil bisa dipilih, dan bisa lebih dari satu. Bawaannya drive tempat Windows.
- Kalau ada dua GPU, tampilkan yang paling sibuk. Klik kartu untuk ganti.
- Warna angka: 80% ke atas `accent`, 95% ke atas `critical`. Untuk disk, batasnya 90% dan 97% dari ruang.
- Suhu tidak ditampilkan, karena butuh driver atau hak admin.
- Angkanya harus selisih maksimal 5 poin dari Task Manager saat beban stabil. Task Manager bisa memakai cara hitung CPU yang berbeda, jadi catat bandingannya. **[UJI]**
- Catatan penerapan (K30): drive dipilih dengan mengeklik kartu Disk, mulai dari drive Windows, dan pilihan kembali ke awal setelah aplikasi dibuka ulang. Hanya drive terpasang tetap yang tampil. Grafik disk menunjukkan lalu lintas baca dan tulis, bukan ruang. Kunci `cards` dan `drives` belum dipakai.

**Cuaca.**
- Open-Meteo, tanpa kunci. Tampilkan sumbernya di halaman About dan cek syarat pemakaian kalau nanti ada versi berbayar.
- Lokasi: pilih kota (bawaan), otomatis dari Windows setelah minta izin, atau koordinat.
- Pencarian kota lewat geocoding Open-Meteo, jeda ketik 300 ms.
- **Today**: suhu sekarang, terasa seperti, kondisi, tertinggi dan terendah, kelembapan, angin, tekanan, dan 6 jam ke depan. **Tomorrow**: ringkasan hari dan peluang hujan. **7 days**: satu kartu per hari. Perbarui tiap 30 menit.
- Tanpa internet, tampilkan data terakhir beserta umurnya.
- Catatan penerapan (K33): cuaca punya halaman sendiri setelah System, dengan aksen `#5AB8FF`, dan mati sampai pengguna memilih lokasi. Koordinat dibulatkan ke dua desimal sebelum dikirim. Permintaan memakai WinHTTP bawaan Windows, jadi tidak ada klien HTTP tambahan. Prakiraan terakhir ada di `%LOCALAPPDATA%\Zenlid\weather.json` dan dihapus saat cuaca dimatikan. Notch tertutup berhenti menampilkan suhu yang lebih tua dari 3 jam.

**Izinkan dari notch.** Lihat 5.5.

### v1.0

**Indikator sistem.** Volume, kecerahan, Caps Lock, baterai lemah, charger. Tampil 1,5 detik. Tidak mencoba menyembunyikan indikator bawaan Windows.

**Jadwal salat.** Dihitung di PC. Metode bawaan Kemenag untuk Indonesia: Subuh 20°, Isya 18°, Asar Syafi'i, ihtiyat 2 menit. Metode lain bisa dipilih. Lokasi ikut cuaca kecuali dibedakan. Selesai kalau selisihnya dengan jadwal resmi Kemenag maksimal 2 menit untuk 5 kota.

**Clipboard.** Tampil di halaman Shelf. 20 salinan terakhir berupa teks dan daftar file. Enkripsi dengan DPAPI. Lewati isi yang ditandai `ExcludeClipboardContentFromMonitorProcessing` atau `CanIncludeInClipboardHistory` bernilai 0. Ada tombol hapus semua.

**Tugas.** Daftar singkat dengan tanda selesai, tenggat opsional, dan hitungan `2/5` hari ini. Disimpan lokal.

**Notifikasi Windows.** Perlu identitas paket dan izin pengguna. Kerjakan terakhir. Kalau terlalu rumit, pindahkan ke setelah 1.0.

**Titik privasi.** Tanda saat mikrofon atau kamera dipakai.

**Tema.** Hitam, kaca, warna aksen, garis tepi, ukuran 100 sampai 150%.

### Setelah 1.0

OCR layar, hitung cepat dan kurs, terjemahan, Google Calendar, pengingat minum.

---

## 7. Pengaturan

`zenlid-settings.exe` dibuka dari ikon gir, ikon tray, atau menu klik kanan. Tata letaknya daftar halaman di kiri dan kartu di kanan. Jendela memudar masuk sambil naik, dan isi halaman naik sedikit sambil memudar masuk; keduanya menghormati preferensi animasi Windows. Jam notch tertutup tetap tepat di tengah, dengan bobot lebih tebal; jam pada header hover mengikuti pusat area isi. Setiap perubahan disimpan otomatis ke `config.json` dan langsung berlaku di notch tanpa restart; nilai yang tidak sah dijelaskan dan tidak disimpan. Jika notch menyimpan setelan lain pada saat yang sama, keduanya digabung. Jendela tidak punya bilah judul: tombol tutup merah ada di kiri atas dan bagian atas jendela bisa diseret.

| Halaman | Isi | Versi |
| --- | --- | --- |
| General | Jalan saat Windows nyala, sembunyi saat aplikasi dimaksimalkan atau layar penuh, bahasa | v0.1 |
| Alerts | Kabar yang aktif, ambang limit, bunyi (Zenlid, Windows atau file sendiri), dan volume | v0.1 |
| Agents | Daftar host, status sambungan dan meter per host, pilihan meter ringkas global, pin dan kecepatan rotasi | v0.1 bertahap |
| Agent setup | Persetujuan setup bersama, pemeriksaan ulang, status per host, hapus hook Zenlid | v0.1 |
| Claude Code | Status hook, diagnostik, path CLI dan status line cadangan | v0.1 |
| Display | Ukuran, jarak dari atas, outline kontras, isi notch tertutup (Music, tanggal dan jam, cuaca, agen) | v0.1 |
| Appearance | Gaya jam, format jam, warna aksen, notch atau pil, ruang judul, maskot. Tema menyusul di v1.0 | v0.1 |
| Tabs | Urutan lewat seret atau Alt+Up/Alt+Down, dan tab yang disembunyikan | v0.5 |
| Music and lyrics | App yang diabaikan (v0.1), jumlah baris lirik, dan lirik di notch tertutup (v0.5) | v0.1 dan v0.5 |
| Weather | Lokasi dan satuan | v0.5 |
| Prayer times | Lokasi, metode, pengingat | v1.0 |
| Timer | Durasi fokus dan istirahat, jumlah sesi, mulai otomatis, bunyi | v0.5 |
| Shelf and clipboard | Hapus setelah diseret, isi maksimal. Clipboard menyusul di v1.0 | v0.5 |
| System | Kartu yang tampil, drive yang dipantau | v0.5 |
| HUD and popups | Indikator yang aktif | v1.0 |
| About | Versi, pembaruan, lisensi, sumber data, buka folder log | v0.1 |

Bagian Agents › Claude Code juga menampilkan hasil pemeriksaan, termasuk apakah program `claude` ditemukan, versinya, status pemasangan hook, asal event terakhir dan waktu pembacaan limit terakhir. Pilihan meter ringkas berlaku untuk kartu host yang sedang tampil; meter dan waktu reset hanya berasal dari provider host tersebut. Jendela `5-hour` atau `Weekly` tidak dibuat bila sumber tidak melaporkannya, dan waktu reset tidak diperkirakan.

Contoh `config.json` lintas versi. [USUL] Lirik daring awalnya mati sampai pengguna mengaktifkannya. `agents.enabled` mengatur halaman Agents. Setelan lama `claude.enabled` mengatur modul Claude, sedangkan `agents.providers` mengatur modul tambahan. Status modul aktif tidak memasang hook atau menyetujui koneksi. Semua kunci fitur masa depan pasif sampai versi terkait tersedia. Aturan validasi ada di [kontrak data](docs/KONTRAK-DATA.md).

```json
{
  "version": 2,
  "agents": {
    "enabled": true, "rotation": "auto", "dwell_ms": 4000, "transition_ms": 320,
    "respect_reduced_motion": true, "show_project_names": false,
    "providers": { "codex": false, "antigravity": false, "gemini_cli": false, "copilot_cli": false }
  },
  "general": { "start_with_windows": true, "auto_update": true, "hide_in_fullscreen": true, "hide_when_idle_minutes": 5, "sounds": true, "sound_volume": 100, "alert_sound": "zenlid", "sound_file": null, "language": "en" },
  "display": { "monitor": "primary", "scale": 125, "offset_top": 0, "style": "notch", "outline": true, "clock_style": "mono", "hours": "auto", "title_width": 130, "accent": "orange", "mascot": true },
  "claude": {
    "enabled": true,
    "cli_path": null,
    "thresholds": [70, 90],
    "right_side": "five_hour",
    "notify": { "permission": true, "done": true, "failed": true, "limit": true, "reset": true },
    "done_min_seconds": 30,
    "statusline_fallback": false,
    "answer_permissions": false,
    "show_cost": true
  },
  "tabs": { "order": ["agents", "music", "timer", "shelf", "tasks", "system"], "hidden": [] },
  "audio": { "enabled": true, "ignored_apps": [], "show_artwork": true, "lyrics": false, "online_lyrics": false, "lyrics_closed": false },
  "timer": { "enabled": true, "focus_min": 25, "short_break_min": 5, "long_break_min": 15, "rounds": 4, "auto_next": false, "sound": true },
  "shelf": { "enabled": true, "max_items": 30, "remove_after_drag": false },
  "system": { "enabled": true, "cards": ["cpu", "ram", "gpu", "disk"], "drives": ["C:"] },
  "weather": { "enabled": true, "location_mode": "city", "city": null, "lat": null, "lon": null, "unit": "c", "show_closed": false },
  "prayer": { "enabled": false, "method": "kemenag", "use_weather_location": true, "remind_minutes": 10 }
}
```

- Untuk migrasi v1 ke v2 ganti ID tab `claude` menjadi `agents` dalam order dan hidden tanpa duplikasi. Pertahankan blok `claude` sebagai setelan provider. Jangan mengaktifkan penyedia, menghubungkan akun atau mengirim data akibat migrasi.
- Catatan penerapan (K34): halaman Tabs memakai sakelar yang sama dengan halaman tiap fitur, jadi mematikan tab juga mematikan fiturnya. Kunci `tabs.hidden` tetap dihormati bila diisi manual, dan dibersihkan saat tab itu dinyalakan. `tasks` tetap ada dalam urutan tetapi belum tampil.
- Kunci yang tidak dikenal dipertahankan. Kunci yang hilang diisi bawaan.
- File yang rusak diganti nama jadi `config.broken.json`, lalu app jalan dengan bawaan dan memberi tahu pengguna.

---

## 8. Arsitektur

### Struktur repo

```text
zenlid/
  Cargo.toml
  crates/
    zenlid-core/       logika murni, tanpa kode Windows
    zenlid-app/        zenlid.exe: jendela, gambar, animasi, sumber data
    zenlid-hook/       zenlid-hook.exe: event, connect, disconnect, statusline
    zenlid-settings/   zenlid-settings.exe
    zenlid-setup/      Zenlid-Setup.exe dan uninstall.exe
  assets/               ikon dan bunyi orisinal
  fixtures/             contoh JSON hooks, usage_report, dan log yang sudah disamarkan
  docs/                 spesifikasi dan hasil uji di temuan.md
  README.md             pintu masuk proyek
  PRD-Zenlid.md         spesifikasi produk
  AGENTS.md             panduan kerja repo
  CLAUDE.md             arahan untuk Claude Code
  tools/package.ps1     installer, ZIP dan SHA-256
```

### Isi `zenlid-core`

| Modul | Tugas |
| --- | --- |
| `limits` | Urai `usage_report` dan status line, gabungkan, kedaluwarsa, ambang |
| `sessions` | Tabel perubahan status di 5.2, urutan, kedaluwarsa |
| `tokens` | Baca JSONL, hitung sekali per pesan, jumlah per hari dan sesi |
| `prices` | Muat tabel harga dan hitung estimasi |
| `view` | Pilih isi kiri, kanan, dan kabar dari keadaan sekarang |
| `format` | Angka, durasi, jam reset |
| `spring` | Pegas eksak |
| `claude_settings` | Tambah dan hapus hook di JSON, tanpa menyentuh disk |
| `lyrics` | Urai LRC, bersihkan judul, pilih baris sesuai posisi |
| `playback` | Hitung posisi lagu di antara dua data dari app |
| `pomodoro` | Urutan fase, waktu selesai, pemulihan setelah tidur |
| `config` | Skema, bawaan, migrasi |

`zenlid-core` tidak boleh mengimpor crate `windows`, dan waktu sekarang selalu jadi parameter. Dengan begitu semuanya bisa diuji tanpa Windows.

### Alur di `zenlid.exe`

- Satu thread utama memegang jendela, keadaan, dan gambar.
- Tiap sumber data jalan di thread sendiri dan mengirim pesan ke thread utama: limit, pipe, log, media, lirik, cuaca, statistik.
- Thread utama tidak pernah membaca disk besar, menunggu jaringan, atau menunggu proses lain.
- Satu instance per pengguna, dijaga dengan mutex bernama. Instance kedua membuka panel lalu keluar.

### Jendela

- Popup dengan `WS_EX_TOPMOST`, `WS_EX_TOOLWINDOW`, `WS_EX_NOACTIVATE`, `WS_EX_NOREDIRECTIONBITMAP`.
- Swap chain DirectComposition dengan alpha premultiplied, digambar Direct2D.
- Klik tembus di luar bentuk dengan region jendela yang ikut bentuk saat ini.
- Per-monitor DPI v2.
- Perangkat grafis yang hilang dibuat ulang tanpa menutup app.
- Kalau RAM Direct3D melewati target, coba `UpdateLayeredWindow` dengan Direct2D software dan catat bandingannya.

### Dependensi yang disetujui

`windows`, `serde`, `serde_json` dengan `preserve_order`, dan satu klien HTTPS kecil tanpa async runtime. Selain itu harus bertanya dulu. `zenlid-settings` memakai kontrol Win32 native lewat crate `windows` ([K22](docs/KEPUTUSAN.md)).

### Lokasi file

| Isi | Lokasi |
| --- | --- |
| Program | `%LOCALAPPDATA%\Programs\Zenlid` |
| Pengaturan | `%APPDATA%\Zenlid\config.json` |
| Data dan cache | `%LOCALAPPDATA%\Zenlid` |
| Log | `%LOCALAPPDATA%\Zenlid\logs`, maksimal 3 file, 1 MB per file |

---

## 9. Batas performa, privasi, dan keamanan

### Performa

**Batas lulus awal B01–B03** untuk proses utama pada build rilis. Batas ini berlaku untuk syarat keluar yang menyebut performa pada bagian 13.

| Kondisi | RAM | CPU |
| --- | --- | --- |
| Diam, tertutup | < 30 MB | < 0,5% |
| Agen bekerja, cincin berputar | < 35 MB | < 1% |
| Panel terbuka | < 60 MB | < 3% |
| `zenlid.exe` | Ukuran file < 5 MB | |

RAM diukur sebagai private working set setelah 1 jam. CPU adalah rata-rata 5 menit terhadap seluruh prosesor. Proses CLI, App Server dan helper diukur terpisah serta dilaporkan juga sebagai total tambahan.

### Sasaran optimasi [USUL]

Cakup seluruh proses yang ditambahkan oleh Zenlid pada waktu yang sama. Gunakan 1 MB = 1.000.000 byte. Data berikut adalah sasaran rekayasa sampai ada bukti dari Windows.

| ID | Kondisi | RAM total | CPU total mesin |
| --- | --- | --- | --- |
| O01 | Diam, listener pasif | ≤ 15 MB | < 0,1% |
| O02 | Musik dan cover | ≤ 20 MB | < 0,3% |
| O03 | Satu sesi agen | ≤ 20 MB | < 0,3% |
| O04 | Tiga sesi bergantian | ≤ 25 MB | < 0,5% |
| O05 | Musik lokal, lirik dan tiga sesi | ≤ 30 MB | < 1% |
| O06 | Panel Agents, tiga sesi dan musik | ≤ 40 MB | < 2% |

Ukur biaya membuka panel, pergantian kartu dan refresh kuota secara terpisah. Target nol present berulang bila tidak ada perubahan. [Protokol pengukuran](docs/PERFORMA.md) mengatur cakupan proses, kondisi pembanding, fase diam, statistik dan cara menyelidiki selisih memori.

### Privasi

- Tidak ada telemetri dan tidak ada server Zenlid.
- Permintaan jaringan langsung Zenlid terbatas pada Open-Meteo, LRCLIB, dan pembaruan GitHub. Semuanya dapat dimatikan. Fase 0 tidak memerlukan permintaan HTTP langsung dari Zenlid.
- Adapter yang disetujui dapat memicu CLI resmi atau App Server untuk kuota. Proses itu dapat berkomunikasi dengan penyedianya. Untuk Claude, Zenlid dapat memicu CLI resmi untuk `/usage`. CLI dapat menghubungi layanan Claude memakai mekanismenya sendiri. Jangan menjanjikan mode offline ketika fitur itu aktif.
- Log tidak pernah berisi perintah, isi prompt, judul lagu, atau lokasi.

### Keamanan

- Jangan membuka `.credentials.json`, Windows Credential Manager, cookie, atau variabel `CLAUDE_CODE_OAUTH_TOKEN`. Anthropic melarang developer mengumpulkan, menyimpan, atau jadi perantara kredensial Claude.ai.
- Tidak ada port jaringan yang dibuka.
- Teks dari luar ditampilkan sebagai teks biasa. Karakter kontrol dan karakter pembalik arah dihapus, supaya perintah tidak bisa disamarkan.
- Jalankan `claude` dengan lokasi lengkap yang ditemukan dari `PATH` atau pengaturan, tidak lewat shell.
- Rak file hanya membuka file atas klik pengguna, dan tidak pernah menjalankannya sendiri.
- Tidak menyuntik DLL ke proses lain dan tidak memakai hook keyboard global.

---

## 10. Kasus khusus

| Kasus | Perilaku |
| --- | --- |
| `claude` tidak ketemu | Limit `--`, dan tautan pemasangan di bagian Agents › Claude Code |
| Belum login | `Sign in to Claude Code`, coba lagi tiap 30 menit |
| Pakai API key | Sembunyikan limit, tampilkan token dan biaya |
| `usage_report` tidak ada | Pakai status line kalau nyala. Jika tidak tersedia, `Limits unavailable`. Sarankan pembaruan hanya bila versi memang penyebabnya |
| Offline | Data terakhir beserta umurnya |
| 10 sesi atau lebih | Panel menampilkan 5, lalu `+5 more` |
| Dua sesi minta izin bersamaan | Antre, yang paling lama lebih dulu, dengan `1 of 2` |
| Spotify ditutup saat lagu jalan | Sisi kiri kembali ke isi berikutnya dalam 2 detik |
| Iklan atau podcast di Spotify | Tampilkan metadata yang tersedia. Pencarian lirik biasanya berakhir dengan `No lyrics found` |
| File di rak ada di drive yang dicabut | Redup dengan `Missing`, kembali normal saat drive terpasang |
| GPU tidak punya penghitung PDH | Kartu GPU disembunyikan |
| PC bangun dari tidur | Cek limit setelah 10 detik, hitung ulang semua waktu |
| Zona waktu atau jam berubah | "Today" dan jam reset dihitung ulang |
| Explorer restart | Notch tetap di atas dan posisinya dipulihkan |
| Nama folder Unicode atau ada spasi | Tampil dan jalan normal |
| App notch lain sedang jalan | Tidak dideteksi. Sebutkan di panduan pemasangan |
| `settings.json` berubah saat Connect | Bandingkan waktu file sebelum menulis, ulangi dari baca kalau berubah |

---

## 11. Pengujian

**Otomatis.** Setiap commit harus lulus tes modul yang sudah masuk fase aktif, format, dan Clippy. Daftar berikut berlaku bertahap sesuai [rencana pengujian](docs/PENGUJIAN.md).

- Setiap baris tabel 5.2, termasuk urutan yang tidak wajar.
- `usage_report` lengkap, sebagian, `null`, dan dengan `kind` baru.
- Connect lalu Disconnect menghasilkan struktur dan urutan kunci semula, termasuk hook lain, bila tidak ada perubahan dari luar. Untuk pemulihan identik per byte, gunakan salinan asli hanya setelah memastikan tidak ada perubahan pengguna.
- Connect dua kali tidak menggandakan entri. JSON rusak tidak ditulis ulang.
- Satu pesan dalam beberapa baris JSONL dihitung sekali.
- Pergantian hari, zona waktu, dan reset yang baru saja lewat.
- Format angka di batas: 999, 1.000, 999.499.999, 999.500.000.
- Pegas berakhir di target yang sama pada 60, 100, dan 165 Hz.
- LRC dengan banyak penanda waktu per baris, baris kosong, dan `[offset]`.
- Posisi lagu saat jeda, geser, dan ganti kecepatan.
- Putaran Pomodoro penuh, jeda di tengah, dan PC tidur melewati akhir fase.
- `cargo clippy` tanpa peringatan dan `cargo fmt --check`.

**Manual, dicatat di `docs/temuan.md`:**

- Sesi terminal dan sesi app desktop jalan bersamaan, statusnya benar.
- Angka limit sama dengan `/usage` dan dengan app desktop.
- Dua monitor dengan refresh rate berbeda, 165 Hz dan 100 Hz.
- Layar penuh, monitor dicabut, PC tidur, dan skala 125% serta 150%.
- Sinkronisasi pada 10 materi uji yang diizinkan dan uji tidak ada pencarian saat lirik dimatikan.
- Seret file masuk dan keluar dengan File Explorer, browser, Discord, dan VS Code.
- Angka CPU, RAM, GPU, dan disk dibandingkan dengan Task Manager.
- RAM dan CPU setelah 1 jam dan setelah 24 jam.
- Copot pemasangan, lalu pastikan `settings.json` bersih.

---

## 12. Build dan rilis

- Rust stable, target `x86_64-pc-windows-msvc`. Profil rilis: `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.
- CI di GitHub Actions memakai `windows-latest`: format, clippy, tes, build.
- Installer per pengguna, tanpa hak admin. Pembaruan mempertahankan pengaturan.
- Rilis berisi installer, zip, dan SHA-256. Penandatanganan kode diputuskan sebelum v1.0. Tanpa itu, Windows akan menampilkan peringatan.
- Winget setelah v1.0 stabil.

---

## 13. Fase kerja

### Fase 0: pembuktian

- [ ] Siapkan workspace dan CI.
- [ ] Jalankan perintah `/usage` di 5.1 dan jawab semua **[UJI]** di sana.
- [ ] Buat helper hook minimal yang mencatat kejadian dari terminal dan app desktop. Simpan contoh yang sudah disamarkan ke `fixtures/`.
- [ ] Buat jendela notch dengan tiga kondisi berisi data palsu, animasi pegas, dan klik tembus.
- [ ] Ukur RAM dan CPU setelah 1 jam.
- [ ] Tulis `docs/temuan.md`.

**Syarat keluar:** limit terbaca tanpa menyentuh token login, hooks masuk dari terminal dan app desktop, animasi adaptif mulus pada monitor 165 Hz, dan RAM di bawah 30 MB.

Kalau `/usage` gagal, uji status line secara terpisah dengan persetujuan pengguna. Laporkan keterbatasan Desktop. Jika animasi atau RAM gagal, ukur sumber beban dan pembanding di bagian 8. Ukur varian native lebih dulu. Pergantian stack memerlukan keputusan terpisah. Perubahan jalur tidak otomatis meluluskan Fase 0.

### Riset paralel sebelum keputusan v0.1 [USUL]

- [ ] Uji sesi sintetis Claude, Codex dan Antigravity, pergantian tiga kartu dan prioritas izin.
- [ ] Nilai CLI dan Desktop masing-masing, termasuk status tanpa kuota dan asal yang tidak diketahui.
- [ ] Uji keterlambatan cover, pemilihan sumber dan lirik sintetis tanpa mengirim metadata Spotify.

Syarat keluar Fase 0 awal tetap berlaku. Kegagalan adapter tambahan dicatat per host. Penambahan ke rilis memerlukan hasil yang lulus dan keputusan pemilik.

### v0.1 · Agents dan Music

- [ ] `zenlid-core` lengkap untuk limit, sesi, token, format, dan tampilan, beserta tesnya.
- [ ] Notch tertutup, kabar, dan tab Agents dengan detail Claude sesuai bagian 4.
- [ ] Connect dan Disconnect sesuai 5.4.
- [ ] Rangka panel dan perpindahan halaman. [USUL] Aktifkan kartu lintas host secara bertahap setelah lulus uji.
- [ ] Suara PC di kiri, dan halaman Music lengkap dengan sampul dan semua kontrol, tanpa lirik.
- [ ] Multi-monitor dan layar penuh.
- [ ] Pengaturan: General, Agents termasuk Claude Code, Display, Music, About.

**Syarat keluar:** angka sama dengan `/usage`, dipakai pemilik 2 minggu tanpa crash, dan semua batas performa terpenuhi.

### v0.5: harian

- [ ] Lirik tersinkron dari LRCLIB (K35). Sisa: geser waktu per lagu dan tampilan 7 baris.
- [ ] Pomodoro dan timer.
- [ ] Rak file.
- [ ] Halaman System: CPU, RAM, GPU, disk.
- [ ] Cuaca dengan pengaturan lokasi.
- [ ] Izinkan dari notch.
- [ ] Halaman pengaturan yang terkait.

**Syarat keluar:** RAM proses utama saat diam masih di bawah 30 MB dengan semua fitur diaktifkan, dan izin dari notch lolos uji: tidak pernah mengizinkan tanpa klik, dan selalu kembali ke dialog biasa kalau app mati.

### v1.0: lengkap

- [ ] Clipboard, tugas, indikator sistem, jadwal salat, titik privasi, tema.
- [ ] Notifikasi Windows, kalau memungkinkan.
- [ ] Installer, pembaruan, dan panduan pemasangan.

**Syarat keluar:** semua tes manual lolos di dua PC berbeda.

---

## 14. Keputusan yang masih terbuka

| Pertanyaan | Paling lambat diputuskan |
| --- | --- |
| Open source atau tertutup, gratis atau ada versi Pro | Sebelum rilis publik pertama |
| Apakah O01 layak menjadi syarat rilis setelah diuji di dua PC? | Sesudah benchmark native |
| Dukung Claude Code di WSL2 | Akhir Fase 0 |
| Host Codex dan Antigravity mana yang lulus uji dan siap dirilis? | Evaluasi per host setelah Fase 0 |
| Sumber lirik apa yang memenuhi syarat? | Sebelum aktivasi daring |
| Sertifikat penandatanganan kode | Sebelum v1.0 |

---

## 15. Sumber

Rujukan awal dari 1.3 dan pemeriksaan dokumentasi untuk draf 1.6. [Daftar sumber](docs/REFERENSI.md) memisahkan fakta dokumentasi dan bukti yang masih diperlukan.

- [Claude Code: hooks](https://code.claude.com/docs/en/hooks)
- [Claude Code: status line](https://code.claude.com/docs/en/statusline)
- [Claude Code: app desktop](https://code.claude.com/docs/en/desktop)
- [Claude Code: mode non-interaktif](https://code.claude.com/docs/en/headless)
- [Claude Code: flag CLI](https://code.claude.com/docs/en/cli-reference)
- [Agent SDK TypeScript: `SDKUsageReport`](https://code.claude.com/docs/en/agent-sdk/typescript)
- [Claude Code: aturan kredensial dan merek](https://code.claude.com/docs/en/legal-and-compliance)
- Referensi fitur: [WacOS](https://github.com/renzyxreal/WacOS), [Nusa](https://nusalabs.app/), [Nutch](https://github.com/fmgoliveira/nutch)

Format log sesi `.jsonl` tidak didokumentasikan resmi. Rinciannya di 5.3 harus dicocokkan dengan file asli di Fase 0.
