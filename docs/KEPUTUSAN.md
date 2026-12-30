# Catatan keputusan produk

[Beranda](../README.md) · [PRD](../PRD-Zenlid.md)

Status **dasar** mengikuti PRD 1.3. **Penjelasan** menyelesaikan ketidakjelasan tanpa menambah fitur. **Usulan** perlu ditinjau sebelum dijadikan perilaku rilis.

| ID | Status | Keputusan dan alasannya |
| --- | --- | --- |
| K01 | Dasar | Tulis dari nol dalam Rust dan Win32. Pelajari pengalaman visual WacOS tanpa menyalin implementasi dan aset |
| K02 | Penjelasan | Angka ringkas berarti kuota terpakai agar konsisten dengan ambang 70/90. Tampilkan sisa di tooltip |
| K03 | Dasar | Jam di atas dan tab di bawah mengikuti revisi 1.3. Mockup dengan tab atas menjadi referensi isi |
| K04 | Penjelasan | Status lokal, kuota akun dan estimasi biaya API adalah tiga hal berbeda. Jangan menebak salah satunya dari yang lain |
| K05 | Penjelasan | PermissionRequest menjadi sumber kabar cepat. Notification cadangan. Mode pasif 5 detik tidak dipakai untuk menunggu keputusan sampai 25 detik |
| K06 | Usulan | Saat reset lewat, tampilkan checking dan angka kosong sampai terkonfirmasi. Alternatif 0% bisa memberi kesan kuota telah pulih |
| K07 | Usulan | Lirik daring mati sampai diaktifkan. Default lama menyala akan mengirim metadata lagu saat fitur tersedia |
| K08 | Usulan | Utamakan jendela pasif. Jangan menjanjikan Esc universal jika hanya bisa diperoleh dengan pemantauan keyboard global |
| K09 | Usulan | Batas awal keputusan sinkron 10 detik dengan timeout hook 15 detik, hanya setelah pengujian terpisah tiap host |
| K10 | Usulan | Ketika marker asal tidak tersedia gunakan unknown. Jangan menebak terminal atau Desktop dari nama folder |

## Revisi 1.5

| ID | Status | Dampak |
| --- | --- | --- |
| K11 | Arah pemilik | Perluas riset sekarang ke Codex CLI dan Desktop, Antigravity dan agen lain. Satu tab Agents menggantikan tab Claude |
| K12 | Usulan | Satu kartu per induk. Rotasi 4 detik dan gerak 320 ms. Perhatian mengalahkan pin |
| K13 | Usulan | Pisahkan sumber meter dari sesi. Pertahankan label waktu dan satuan sumber |
| K14 | Usulan | Album art mengikuti thumbnail Windows. Lirik di Zenlid hanya untuk materi yang memenuhi syarat. Spotify diarahkan ke fitur resminya |
| K15 | Usulan | Riset tidak mengaktifkan host, menulis settings pengguna atau mengubah tanggal rilis |

## Pertanyaan yang belum perlu menghambat prototipe

| Kapan | Pertanyaan | Bukti untuk menentukan pilihan |
| --- | --- | --- |
| Akhir Fase 0 | Apakah status line layak menjadi sumber utama jika probe gagal? | Keberadaan meter pada tiap paket dan dukungan Desktop tanpa terminal |
| Akhir Fase 0 | Perlu dukungan WSL2? | Kebutuhan pemilik dan bukti komunikasi lokal yang aman |
| Sebelum v0.5 | Apakah keputusan langsung aman per host? | H05 dan H06, urutan callback dan perilaku host setelah pembatalan |
| Setelah pembuktian | Host Codex dan Antigravity mana yang siap? | Uji event, kuota, keluaran pasif dan overhead per versi |
| Sebelum distribusi publik | Lisensi MIT dan gratis sudah diputuskan (K36). Periksa dependensi dan syarat layanan | Hak distribusi aset, dependensi dan syarat tiap layanan |
| Sebelum v1.0 | Bagaimana penandatanganan rilis? | Identitas penerbit, biaya, verifikasi installer dan pembaruan |

Catat perubahan keputusan dengan tanggal, pilihan, alasan, dampak, bukti dan persetujuan pemilik. Pertahankan riwayat jika hasil pengukuran mengubah asumsi awal.

## Revisi 1.6

| ID | Status | Dampak |
| --- | --- | --- |
| K16 | Usulan | Bandingkan total tambahan O01 ≤ 15 MB dengan pengamatan Nusa setelah menyamakan definisi. Pertahankan B01–B03 sebagai ambang awal |
| K17 | Desain | SVG per layar bisa diedit. HTML berfungsi sebagai simulasi lokal. Renderer produk tetap Rust dan Win32 |
| K18 | Usulan | Utamakan hook dan snapshot resmi. File sesi lokal hanya fallback teruji, tidak membuktikan aktivitas semua chat Desktop |
| K19 | Desain | Pratinjau izin pasif mengarahkan pengguna ke host. Tombol keputusan langsung menunggu uji versi lanjutan |

## 28 Desember 2026

| ID | Status | Dampak |
| --- | --- | --- |
| K20 | Arah pemilik | Notch hanya muncul di monitor utama Windows. Pilihan ikut kursor pada PRD dihapus |
| K21 | Arah pemilik | Seluruh pengembangan v0.1 boleh berjalan tanpa menunggu uji manual Fase 0. Ini menggantikan pengecualian A1/A2 murni agar tugas independen tidak terhenti. Syarat keluar, persetujuan rilis dan isolasi profil uji tetap berlaku |

## 29 Desember 2026

| ID | Status | Dampak |
| --- | --- | --- |
| K22 | Arah pemilik | `zenlid-settings.exe` memakai kontrol Win32 native lewat crate `windows`, tanpa toolkit atau dependensi baru. Bentuk halusnya digambar dengan GDI+ bawaan Windows. Ukuran build rilis 528.384 byte. Konsekuensinya, tata letak, DPI dan kontras tinggi dirawat sendiri. Waktu buka dan aksesibilitas belum diukur |
| K23 | Arah pemilik | Sembilan jam pengukuran B01–B03 tidak akan dijalankan. Batasnya tetap belum terbukti dan penggantinya belum diputuskan |
| K24 | Arah pemilik | Animasi disamakan dengan prototipe. Transisi mengikuti refresh monitor, menggantikan batas 75 fps. Cincin dan equalizer berjalan di compositor pada refresh monitor, menggantikan 30 fps. B02 tidak lagi mengukur cincin 30 fps |
| K25 | Arah pemilik | Music menampilkan pemutar dan browser, bukan mixer atau terminal. Sesi media Windows tetap mendukung pemutar lain yang mendaftar; suara tanpa sesi hanya menjadi sumber untuk pemutar atau browser yang dikenali. Browser tidak menampilkan tombol lirik |
| K26 | Arah pemilik | Notch live diperkecil ke 80% grid desain dan menyempit lagi ketika tidak ada aktivitas. Fullscreen tetap menyembunyikan notch, tetapi hover tengah tepi atas membukanya sementara tanpa mengambil fokus. Opsi fullscreen yang ada mengatur perilaku ini |
| K27 | Arah pemilik | Notch sembunyi setelah beberapa menit tanpa aktivitas dan muncul lagi lewat hover tengah tepi atas atau aktivitas baru. Nilai bawaan 5 menit disetujui pemilik, dengan pilihan Off, 1, 5 dan 10 menit |
| K28 | Arah pemilik | Hitung mundur cepat (bagian B2) dikerjakan sebelum v0.5. Ini tidak membuka Pomodoro atau fitur v0.5 lain. Bunyi memakai nada buatan Zenlid, mengikuti Notification sounds dan tetap terdengar saat notch tertutup layar penuh, kecuali mode Pause aktif |
| K29 | Arah pemilik | Rak file (B3) dikerjakan sebelum v0.5. Ini tidak membuka Clipboard atau fitur v0.5 lain. Zenlid hanya menyimpan lokasi file dan tidak pernah menerima drop sebagai pemindahan. Menyeret keluar menyalin, dan memindah hanya jika Shift ditahan |
| K30 | Arah pemilik | Halaman System (B4) dikerjakan sebelum v0.5. Ini tidak membuka fitur v0.5 lain. Angka CPU mengikuti ukuran utility seperti Task Manager karena waktu sibuk dari `GetSystemTimes` berselisih lebih dari 5 poin saat beban |
| K31 | Arah pemilik | Pomodoro (sisa B2) dikerjakan sebelum v0.5. Halaman Timer punya mode Focus dan Countdown, dan hanya satu yang berjalan. Reset ganda diganti dua tahap yang terlihat: Reset, lalu New round |
| K32 | Arah pemilik | Cuaca (B5) disetujui, dengan lokasi diatur dari Settings |
| K33 | Arah pemilik | Cuaca (B5) dikerjakan sebelum v0.5. Ini tidak membuka fitur v0.5 lain. Halamannya sendiri dan mati secara bawaan. Layanan gratis Open-Meteo hanya untuk pemakaian nonkomersial, jadi versi berbayar atau beriklan memerlukan langganan atau sumber lain |
| K34 | Arah pemilik | Pengaturan tab (B7) dikerjakan sebelum v0.5. Satu sakelar per fitur, ditampilkan di halaman Tabs dan di halaman fiturnya, supaya tidak ada tab yang tersembunyi tetapi masih bekerja |
| K35 | Arah pemilik | Lirik boleh memakai internet dan lagu dari Spotify ikut dicarikan di LRCLIB. Ini menggantikan batas K14 dan K25 untuk lirik, dan dikerjakan sebelum v0.5 tanpa membuka fitur v0.5 lain. Tetap mati sampai diaktifkan (K07). Lirik tidak ditulis ke disk. Pemilik sudah diberi tahu bahwa aturan pengembang Spotify melarang integrasi dengan lirik layanan lain; Zenlid tidak memakai Spotify Platform, dan penerapannya belum jelas. Tinjau lagi sebelum distribusi luas atau komersial |
| K36 | Arah pemilik | Cuaca tampil secara bawaan. Tanpa lokasi pilihan tidak ada permintaan jaringan, dan halamannya mengarahkan ke Settings. Zenlid gratis, open source dan tidak dijual, sesuai batas nonkomersial Open-Meteo pada K33. Lisensinya MIT |
| K37 | Arah pemilik | Codex, Antigravity dan Oh My Pi (omp) dikerjakan sebelum v0.5 untuk status sesi. Masing-masing disambungkan lewat klik di halaman Other agents. Kuota, token dan jawaban izin dari notch tidak termasuk. `agents.providers` di konfigurasi tidak dipakai; berkas hook di tiap agen yang menentukan sambungan |
| K38 | Arah pemilik | Tampilan notch mengikuti gaya referensi pemilik dengan gambar buatan sendiri: bahu melengkung, jam, `persen \| jendela`, **Minimal notch**, **Date & time**, navigasi titik, angka titik di Timer, **Stopwatch**, dan cuaca Today, Tomorrow dan 7 days. Aksen Timer tetap ungu. Sumber cuaca pindah dari notch ke Settings, tempat atribusi CC BY 4.0 tetap tampil |
| K39 | Arah pemilik | Limit Codex, Antigravity dan omp dibaca lewat perintah resmi masing-masing setelah agen itu disambungkan: `codex app-server`, `agy usage --json` dan `omp usage --json`. Ini menggantikan batas kuota di K37. Zenlid tidak membaca berkas login dan hanya menyimpan persen serta waktu reset di memori. Jadwalnya sama dengan Claude: 5 menit saat ada yang bekerja, 30 menit saat diam. Peringatan ambang masih hanya untuk Claude |
| K40 | Arah pemilik | Larangan internal pemakaian logo agen di PRD, UX dan temuan dihapus atas arahan pemilik untuk kebutuhan bundling logo agen. Pemilik sudah diberi tahu bahwa lisensi MIT Zenlid tidak mencakup hak merek dagang vendor (Anthropic, OpenAI, Google, dll.); periksa izin masing-masing vendor sebelum distribusi publik |
| K41 | Arah pemilik | Terapkan setup otomatis untuk adapter pasif Claude Code, Codex, Antigravity, dan Oh My Pi seperti pola Code Island. Persetujuan global menggantikan tombol per agen di K37. Mulai ulang atau tinjau hook dalam host bila diperlukan. SVG tidak membuktikan dukungan adapter. Tidak mengubah ketentuan izin, isolasi profil uji, atau rilis |
| K42 | Arah pemilik | Adapter pasif diperluas ke OpenCode, Cursor dan Pi. OpenCode memakai satu plugin global yang melayani versi 1 dan 2, Cursor memakai `~/.cursor/hooks.json`, Pi memakai extension global. Setup otomatis K41 berlaku juga untuk ketiganya. Ketiganya tidak punya perintah resmi untuk kuota akun, jadi hanya aktivitas dan model yang tampil. Cline, Roo Code dan ChatGPT Desktop belum didukung: tidak terpasang atau tidak punya kontrak yang cukup. Folder setelan saja bukan bukti agen terpasang |
| K43 | Arah pemilik | Alert bisa memakai file MP3, WAV atau WMA milik pemilik, dengan volume 0–100% di Settings › Alerts. Volume berlaku juga untuk nada Timer, tetapi nada itu tetap buatan Zenlid (K28). File diputar paling lama 10 detik lewat pemutar bawaan Windows, tanpa dependensi baru. Jika file tidak bisa dibuka, bunyi Windows dipakai |
| K44 | Arah pemilik | Geist dan JetBrains Mono (SIL OFL 1.1) dibundel tanpa diubah di `assets/fonts` dan menggantikan Segoe UI Variable. Pemilik mengusulkan JetBrains Mono; dipakai untuk angka saja karena semua teks monospasi memotong judul lagu lebih cepat. Logo baru, wajah dengan notch dan mata terpejam (kelopak = lid), dipilih pemilik dan digambar di PhotoCraft; sumbernya di `assets/logo`. Ini pengecualian aset untuk aturan gambar dari nol |
| K45 | Arah pemilik | Bunyi bawaan alert dibuat sendiri dan dibedakan: naik dua kali saat butuh jawaban, turun saat selesai. Bunyi Windows dan file sendiri tetap bisa dipilih (K43). Settings menyimpan otomatis, tanpa Save, Reload atau minimize, dengan tombol tutup merah di kiri. Volume Music mengatur semua aliran suara milik app itu |
| K46 | Arah pemilik | Volume Music menggerakkan slider di dalam pemutar, bukan hanya volume Windows. Zenlid mencarinya lewat aksesibilitas Windows pada jendela pemutar yang sedang berbunyi, dan hanya membaca atau mengubah slider bernama volume. Browser dikecualikan karena ini menyalakan aksesibilitas untuk semua halaman; di sana volume Windows tetap dipakai |
| K47 | Arah pemilik | Notch tertutup serapat isinya di kedua sisi. Jam berdiri di antara keduanya dan boleh bergeser dari tengah layar; ini menggantikan jam di tengah pada K38. Judul lagu dipotong elipsis pada 130 DIP, dapat diubah ke 90, 180 atau 240 di Settings › Appearance. Lirik tetap mendapat 172 DIP karena panjang tiap baris berbeda |
| K48 | Arah pemilik | Maskot wajah Zenlid tertidur 1,6 detik sebelum notch sembunyi karena layar tertutup atau idle. Tidak muncul saat notch kembali, saat notifikasi menutup, atau bila animasi Windows mati. Menggantikan penundaan maskot di roadmap |
| K49 | Arah pemilik | Jam punya lima gaya: Mono, Clean, Dots, Pixels dan Segments. Settings mendapat halaman Appearance dengan gaya jam, format 12/24 jam, enam warna aksen, bentuk notch atau pil, ruang judul dan maskot. Warna aksen menggantikan oranye bawaan di seluruh notch, bukan warna status gagal |
| K50 | Arah pemilik | Halaman Weather dan System boleh bergerak selama terlihat: 30 dan 15 bingkai per detik. Berhenti saat halaman ditutup atau animasi Windows mati, jadi aturan tanpa gambar aktif saat diam tetap berlaku. System menambah jaringan dan lama PC menyala |
| K51 | Arah pemilik | Installer per pengguna dibuat sendiri (`zenlid-setup`), tanpa alat atau dependensi baru. Versi menjadi `0.1.0-beta.1`. Ini paket uji, bukan kelulusan Fase 0 atau rilis publik; penerbitan di GitHub tetap menunggu perintah pemilik |
| K52 | Arah pemilik | Pembaruan otomatis lewat GitHub Releases, menyala secara bawaan dan dapat dimatikan di Settings › General. Hanya salinan yang dipasang installer yang memperbarui diri. Installer harus cocok dengan SHA-256 dari GitHub dan dijalankan saat notch sepi. Hash itu bukan tanda tangan: siapa pun yang menguasai repo menguasai pembaruan. Penandatanganan kode tetap harus diputuskan sebelum v1.0 |
| K53 | Arah pemilik | `v0.1.0-beta.1` diterbitkan di GitHub sebagai prarilis supaya orang bisa mengunduhnya. Fase 0 tetap belum lulus. Pemilik sudah diberi tahu bahwa exe belum ditandatangani dan hak merek logo agen (K40) belum diurus |
