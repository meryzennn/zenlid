# Temuan pengujian Zenlid

[Prosedur Fase 0](FASE-0.md) · [Matriks pengujian](PENGUJIAN.md)

**27 Desember 2026 · P0-01 lulus di Windows lokal dan GitHub Actions.** Tanda — berarti belum ada pengukuran. Referensi teknis tidak dianggap bukti eksekusi.

## Ringkasan Fase 0

| Tugas | Bukti yang diperlukan | Status | Referensi hasil |
| --- | --- | --- | --- |
| P0-01 | Workspace, format, Clippy, tes, release dan CI Windows | Lulus | [Hasil P0-01](#p0-01--workspace-dan-ci-windows) |
| P0-02 | Meter, kecocokan host, biaya, waktu dan memori CLI | Meter CLI terbukti; pembandingan host tertunda | [Hasil P0-02](#p0-02--pemeriksaan-awal-sumber-limit) |
| P0-03 | Hook CLI dan Desktop, sumber sesi, privasi serta sampel JSONL | Hook CLI nyata terbukti dalam mode `-p` serta dialog izin interaktif yang disetujui dan ditolak; struktur JSONL dan izin subagent terbukti dalam mode `-p`; Desktop belum diuji | [Hasil CLI nyata](#p0-03--hook-cli-nyata) |
| P0-04 | Tiga keadaan, klik tembus, fokus dan DPI | Skala 100, 125 dan 150% serta kunci monitor utama terbukti dengan input sintetis; klik fisik, penukaran dan pencabutan monitor tertunda | [Hasil skala](#p0-04--skala-125-dan-150) |
| P0-05 | Pegas, perubahan target, pacing adaptif dan status diam | Pacing dan pegas lulus tes otomatis; geometri transisi lulus smoke rilis. Interval present aktual dan penilaian pemilik pada build adaptif tertunda | [Hasil P0-05](#p0-05--animasi-bentuk-notch) · [Pacing adaptif](#gate-otomatis-dan-pacing-adaptif) |
| P0-06 | Private working set, CPU dan ukuran binary | Dua run B01 valid pada binary lama. Dua percobaan lain terhenti karena label classifier, bukan bukti fullscreen aktual | [Pengukuran P0-06](#p0-06--baseline-diam-prototipe) |

## P0-01 · Workspace dan CI Windows

**Run P0-01-local, 27 Desember 2026 (UTC+7).** Windows 11 23H2 x64, build 22631.4169. Rust dan Cargo 1.101.0 (`stable-x86_64-pc-windows-msvc`), toolset MSVC 14.51.36231, Windows SDK 10.0.28000.0, Git 2.45.2.windows.1. Folder sumber belum memiliki metadata Git sehingga run ini tidak memiliki ID commit. Rust dipasang di direktori temporer `%TEMP%\zenlid-p0-01-rust`, dengan `CARGO_HOME`, `RUSTUP_HOME` dan `PATH` diatur per proses.

| Pemeriksaan | Hasil |
| --- | --- |
| `cargo generate-lockfile --offline` | Lulus. Lockfile berisi tiga crate lokal |
| `cargo fmt --all -- --check` | Lulus |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lulus tanpa peringatan |
| `cargo test --workspace` | Lulus. Dua tes startup menjalankan kedua executable, memeriksa exit sukses dan stdout/stderr kosong |
| `cargo build --workspace --release --target x86_64-pc-windows-msvc` | Lulus. Kedua executable rilis juga dijalankan dengan stdin tertutup dan keluar dengan kode 0 tanpa keluaran |
| `cargo check --locked -p zenlid-core --target x86_64-unknown-linux-gnu` | Lulus dari Windows. Ini pemeriksaan kompilasi, tanpa eksekusi tes Linux |
| Workflow GitHub Actions | Lulus pada `windows-latest` untuk commit `f288c71`. Format, Clippy, tes, build MSVC dan verifikasi executable selesai. [Run Windows CI](https://github.com/meryzennn/zenlid/actions/runs/52060822580) |

| File di `target/x86_64-pc-windows-msvc/release/` | Format dan subsistem | Ukuran |
| --- | --- | ---: |
| `zenlid.exe` | PE x64, Windows GUI | 105.984 byte |
| `zenlid-hook.exe` | PE x64, Windows Console | 105.472 byte |

Workspace virtual memakai edisi Rust 2024 dan profil rilis sesuai PRD bagian 12. Core adalah library portabel yang melarang `unsafe`. Clippy mewajibkan dokumentasi blok `unsafe` di seluruh workspace. Kedua titik masuk langsung selesai. Tabel dependensi workspace siap menampung dependensi yang dipakai bersama ketika diperlukan. P0-01 memakai pustaka standar saja. Workflow memakai checkout yang dikunci ke SHA dan akses `contents: read` untuk menjalankan pemeriksaan saat push atau pull request.

**Konteks status kini.** P0-01 dan CI Windows lulus. P0-02 memiliki bukti meter CLI satu kali dan simulasi UI; pembandingan Desktop masih tertunda. P0-03 memiliki bukti hook CLI nyata dan pengujian helper sintetis; Desktop belum diuji. P0-04 masih menunggu klik fisik dan penukaran monitor. P0-05 masih menunggu 60/100 Hz dan penilaian visual pemilik. P0-06 memiliki dua run B01 valid pada binary lama; dua percobaan berikutnya terhenti karena label classifier, bukan bukti fullscreen aktual. Ketiga run perlu diulang pada binary baru. Fase 0 belum selesai. Pengembangan A1–A7 berjalan sesuai [K21](KEPUTUSAN.md); [bukti manual](#checklist-menunggu-pemilik) masih diperlukan.

## P0-02 · Pemeriksaan awal sumber limit

**28 Desember 2026 · Simulasi tampilan tanpa meter lengkap.** Pada rilis Windows x64, 96 DPI, tombol `Test limits` di demo Agents menampilkan enam keadaan berbeda: kedua meter tersedia, hanya 5 jam (0%), hanya mingguan, data terakhir saat offline (20 menit), timeout dan CLI tidak terpasang. Cuplikan panel dan kartu tertutup membedakan `0%` dari `--`. Ketika offline, kartu tertutup meredupkan angka terakhir. Setelah satu siklus, tampilan pertama kembali. Pin dan antrean izin bertahan; klik di posisi tombol saat tab Music terbuka tidak mengubah meter. Proses keluar 0.

RTK: format, Clippy, tujuh tes `zenlid-app` dan build rilis MSVC lulus. Semua nilai dan usia data di atas sintetis. Ini bukti tampilan P0-02, bukan bukti pembacaan atau penyimpanan kuota akun, pengujian gangguan CLI asli atau validasi D01 lengkap.

**27 Desember 2026 (UTC+7), Windows 11 x64.** Claude Code 2.1.341 tersedia sebagai executable native dalam paket npm. `--version` dan `--help` berhasil dari direktori probe kosong dengan `CLAUDE_CONFIG_DIR` baru. Help mencantumkan `--print`, `--output-format`, `--verbose`, `--safe-mode` dan `--no-session-persistence`. Ini bukti dukungan flag pada build lokal. Dokumentasi SDK menyebut bentuk terstruktur `usage_report` masih eksperimental. [Referensi CLI](https://code.claude.com/docs/en/cli-reference) · [Referensi SDK](https://code.claude.com/docs/en/agent-sdk/typescript)

**Hasil probe noninteraktif.** Dua percobaan dipicu setelah langkah interaktif pemilik. Percobaan pertama tidak menghasilkan bukti karena pembungkus PowerShell tidak mencetak ringkasan. Percobaan pengganti disetujui pemilik setelah perbaikan pembungkus diuji dengan data sintetis.

| Pemeriksaan | Hasil probe pengganti |
| --- | --- |
| Login dan direktori | CLI melaporkan login langganan Claude pada direktori uji yang cocok |
| Exit dan durasi proses | Exit 0, 1.957 ms |
| Laporan terstruktur | `usage_report` terbaca, tanpa baris JSON tak valid |
| Meter dengan persentase dan waktu reset | `session`, `weekly_all`, dan `weekly_scoped` |
| Puncak working set teramati | 136.552.448 byte untuk proses Claude Code selama probe, disampel hingga tiap 50 ms |
| Indikasi aktivitas model atau biaya | Tidak muncul pada field yang diperiksa. Biaya aktual dan perubahan penghitung akun belum diverifikasi |

Angka kuota, waktu reset, dan payload mentah tidak dicatat. Hasil ini membuktikan pembacaan meter pada satu build CLI dan profil uji. Kesamaan persentase dan reset terhadap CLI interaktif serta Claude Desktop masih belum diverifikasi.

**Prasyarat pembandingan Desktop.** Claude Desktop terdeteksi sebagai paket Windows versi 20.3155.1.0 dan sedang berjalan. Profil uji untuk proses Desktop belum terverifikasi. Pengaturan `CLAUDE_CONFIG_DIR` di terminal uji hanya membuktikan isolasi CLI. Windows Sandbox tidak ditemukan pada lokasi executable standar. Pembandingan Desktop tertunda sampai tersedia profil Windows uji atau isolasi Desktop yang dapat diverifikasi. [Panduan Claude Code di Desktop](https://code.claude.com/docs/en/desktop)

**Alat ukur lokal.** [`tools/Test-UsageReport.ps1`](../tools/Test-UsageReport.ps1) memverifikasi login profil uji sebelum menjalankan satu probe, membatasi waktu tunggu ke 30 detik, dan merangkum meter yang dikenal, waktu, puncak working set yang sempat teramati, serta tanda aktivitas model. Output CLI diproses dalam memori. Gunakan angka meter hanya untuk pembandingan lokal. Tiga pemeriksaan sintetis dengan `-SelfTest` lulus. Uji profil tanpa login juga berhasil menghentikan skrip sebelum probe.

**28 Desember 2026 · Ringkasan probe sintetis.** `Test-UsageReport.ps1 -SelfTest` lulus sembilan skenario pada Windows PowerShell 5.1 melalui RTK, tanpa memulai Claude. Laporan hilang, JSON rusak, daftar null, kosong, salah bentuk, jenis tidak dikenal dan angka tak valid tidak menghasilkan meter palsu. Skenario parsial mempertahankan 100% mingguan walau reset tidak memiliki zona dan entri lain gagal. Skenario lengkap mempertahankan 0% serta 38,5%. Nama jenis asing dan entri rusak dihitung terpisah. Belum menguji probe akun dengan versi alat ini.

**Konteks untuk melanjutkan.** Bandingkan jendela, persentase dan waktu reset pada CLI interaktif dan Claude Desktop lokal dengan akun uji yang sama serta waktu pengamatan berdekatan. Jika perlu probe lagi, jalankan `tools/Test-UsageReport.ps1 -RunId <ID profil uji> -BaselineChecked` hanya setelah pemilik menyetujui pengulangan sesuai [P0-02](FASE-0.md#p0-02--uji-sumber-limit-satu-kali). Pembandingan biaya dan pengukuran berulang masih tertunda.

## P0-03 · Transport event sintetis

`zenlid-hook.exe --demo-notice` dan `--demo-clear` mengirim JSON UTF-8 dengan LF untuk satu sesi demo. Helper tetap sunyi dengan exit 0 jika pipe hilang, sibuk, atau pengiriman gagal. `ZENLID_PROBE` mencegah pengiriman. Pipe demo memakai nama berbasis SID pengguna dan nomor sesi Windows, DACL eksplisit untuk SID pengguna, penolakan klien remote, dan I/O overlapped. Satu thread lokal menunggu I/O dan aplikasi menerima sinyal ketika status baru tersedia. Event terbaru menggantikan status lama untuk sesi sintetis tunggal. Payload dan SID tidak ditulis ke log.

| Pemeriksaan rilis Windows | Hasil |
| --- | --- |
| Format, Clippy, tes dan build rilis MSVC x64 | Lulus. Dua belas tes mencakup validasi JSON, pemulihan dari klien macet, status terbaru setelah rentetan event, dan shutdown saat koneksi tertunda |
| Uji antarexecutable di desktop | Kabar muncul dan hilang, duplikat tidak mengubah keadaan, event probe serta JSON rusak diabaikan. App keluar bersih saat klien masih tersambung |
| Satu pengamatan waktu | 46 ms dari peluncuran helper sampai perubahan geometri pertama teramati. Ini mencakup startup helper dan sampling jendela. Helper keluar tanpa output dalam 66 ms saat pipe tidak ada dan 29 ms saat sibuk |
| Ukuran file | `zenlid.exe` 239.104 byte. `zenlid-hook.exe` 123.904 byte |

**Jalur demo.** Dua perintah di atas tetap khusus satu sesi demo. [Kontrol demo](../README.md#send-a-synthetic-event) tidak mengaktifkan penerima Claude.

### P0-03 · Pratinjau pasif dua sesi

**27 Desember 2026, Windows x64.** `zenlid.exe --claude-preview` dan `zenlid-hook.exe event` memakai pipe terpisah per pengguna, sesi Windows dan ID profil uji. [Cara mencoba](../README.md#try-the-passive-claude-preview) memakai [fixture sintetis](../fixtures/claude-hooks.jsonl). Pemeriksaan pola `CLAUDE_CONFIG_DIR` memisahkan kanal; ini bukan bukti bahwa host Desktop memakai profil tersebut. Tidak ada pemasangan hook atau akses akun.

- Format, Clippy dengan `-D warnings`, `cargo test --locked --workspace` (20 tes) dan build rilis MSVC x64 lulus lewat RTK. Ukuran `zenlid.exe` 299.008 byte dan `zenlid-hook.exe` 248.320 byte.
- Pada uji antarexecutable, dua sesi menunggu tampil sebagai `Claude #1` dan `Claude #2`. Panel menampilkan `1 of 2 · Review in Claude` tanpa kontrol keputusan. Setelah `PostToolUse` sesi pertama, bentuk kabar tetap terlihat sampai `StopFailure` sesi kedua. Preview kembali ke bentuk tertutup dan keluar dengan kode 0 saat ditutup.
- Helper keluar 0 tanpa stdout/stderr ketika penerima tidak ada, profil berbeda, probe aktif, JSON rusak, masukan melebihi 256 KiB atau stdin tidak ditutup pengirim. Tidak ada kabar dari event anak. Tes core memeriksa pemilihan field, urutan perhatian dan notifikasi ganda.
- Hasil terbatas pada event sintetis dalam urutan penerimaan. Asal tetap `unknown`. Korelasi event terlambat, beberapa permintaan dalam satu sesi, latensi H03/H04, kompatibilitas CLI/Desktop dan format transkrip nyata belum terbukti.

**Durasi sesi, 28 Desember 2026.** Pada build rilis Windows x64 di 96 DPI, sesi sintetis pertama menunjukkan `Working · 0m 01s` setelah `PostToolUse`. Setelah `Stop`, label `Done · 0m 01s` tidak berubah pada dua cuplikan berselang 1,06 detik. Panel Agents menampilkan sesi kedua yang sedang bekerja dan durasi akhir sesi pertama. Pratinjau ditutup dengan kode 0.

Jam monoton simulasi memeriksa batas 30 menit sejak aktivitas alat terakhir, hilangnya hasil dari notch tertutup setelah 10 menit tanpa menghapus baris panel, waktu tunggu izin, prompt baru dan jadwal dua sesi. Ini bukan pengukuran selama 30 menit atau uji host nyata. Melalui RTK: format dan Clippy lulus, 7 tes Claude di core, 3 tes pustaka hook, 5 tes aplikasi dan build rilis MSVC lulus.

**P0-03 / H02 · Antrean lintas sesi, 28 Desember 2026.** Build rilis Windows x64 di 96 DPI menerima 10 sesi sintetis melalui profil uji terisolasi. `Notification.permission_prompt` sesi pertama, pertanyaan sesi kedua, lalu `PermissionRequest` dan notifikasi ulang sesi pertama menghasilkan satu baris untuk setiap sesi. Label pertama menjadi `Bash permission` tanpa berpindah urutan. Nama alat di luar daftar yang dikenali tidak diteruskan. Perintah dan argumen tetap dibuang.

Klik **Next**, **Prev** dan pesan roda mouse sintetis mencapai halaman terakhir tanpa mengubah permintaan teratas. Setelah `SessionEnd` pertama, halaman menyesuaikan ke baris 7–9 dan pertanyaan kedua menjadi prioritas. `StopFailure` berikutnya tidak memindahkan tab Music. Klik pemberitahuan membuka kembali halaman pertama Agents. Proses uji keluar 0.

RTK: format, Clippy, 9 tes Claude, 3 tes pustaka hook, 1 tes startup, 5 tes aplikasi dan build rilis MSVC lulus. Cakupan H02 terbatas pada pemberitahuan yang tumpang tindih saat sesi masih menunggu. Belum membedakan beberapa permintaan bersamaan dalam satu sesi atau memastikan asal notifikasi setelah sesi selesai. Bukan uji host nyata.

**P0-03 / H02 · Event terlambat setelah penutupan, 28 Desember 2026.** Pada pratinjau rilis Windows x64 di 96 DPI dengan profil sintetis, `Stop` tetap menampilkan hasil akhir setelah notifikasi dan aktivitas alat susulan. Sesudah `SessionEnd`, pengiriman ulang notifikasi, permintaan izin dan aktivitas alat tidak memunculkan baris lama. Pertanyaan sesi lain tetap di depan. Prompt baru dengan ID yang sama membuka sesi dengan alias baru dan durasi nol. Proses uji keluar 0. Sampel awal 100 ms belum menunjukkan perubahan; pemeriksaan dengan jeda awal 360 ms lulus. Ini bukan pengukuran latensi hook.

Tes core juga mencakup `SessionEnd` sebelum sesi terlihat, pesan lama yang menyusul prompt baru, notifikasi ganda saat hasil alat dalam perjalanan dan kapasitas riwayat terpisah dari sesi aktif. RTK: format, Clippy, 12 tes Claude, 3 tes pustaka hook, 1 tes startup, 5 tes aplikasi dan build rilis MSVC lulus. Batas bukti: riwayat 64 ID yang berakhir hanya di memori proses. Waktu helper bukan bukti identitas giliran host.

**P0-03 / H04 · Counter event helper.** Helper mengirim nilai `QueryPerformanceCounter` sebelum event ke pipe. `at` adalah counter QPC mentah, bukan Unix milliseconds; contoh di kontrak data dan PRD memakai fixture counter sintetis. Field reducer memakai nama satuan-netral (`helper_at`, `ended_at`); QPC mengurutkan event antarproses, sementara `Instant` UI mengukur durasi. Seluruh pemeriksaan repo via RTK lulus: format, Clippy workspace, tes workspace (11 app, 1 startup app, 26 core, 5 hook, 1 startup hook), build rilis MSVC, smoke test app rilis, dan `cargo doc --locked --workspace --no-deps`. Bukti tetap sintetis; belum mengukur event hook Claude nyata atau latensi present.

**P0-03 / H03 · Helper macet dan pipe sibuk, 28 Desember 2026.** Helper kini membaca stdin sebelum membuka pipe, sehingga proses yang masih menunggu masukan tidak lagi menahan satu-satunya koneksi. Batas 25 ms berlaku dari awal pengiriman sampai penulisan selesai. Pada build rilis Windows x64 di 96 DPI dengan profil sintetis, 8 dari 8 `PermissionRequest` tampil saat dua helper lain macet.

Waktu proses diukur dari luar, 20 sampel per kondisi. Semua keluar 0 tanpa stdout/stderr.

| Kondisi | Median (ms) | Maksimum (ms) | Di atas 50 ms |
| --- | --- | --- | --- |
| Pipe tidak ada | 12,9 | 78,6 | 1 |
| Terkirim | 11,8 | 14,2 | 0 |
| Probe aktif | 11,9 | 14,0 | 0 |
| stdin tidak ditutup | 46,1 | 48,0 | 0 |
| Pipe ditahan klien lain | 21,1 | 36,0 | 0 |

Satu-satunya sampel di atas target adalah peluncuran pertama setelah build; penyebabnya belum dipastikan. Target < 50 ms karena itu belum terbukti untuk peluncuran dingin. Dari peluncuran helper sampai lebar notch pertama kali berubah tercatat 27–32 ms. Ini bukan frame kabar yang sudah terbaca dan bukan H04 pada host nyata. `zenlid-hook.exe` berukuran 250.880 byte. Bila pipe tetap sibuk sampai batas waktu, event dibuang tanpa pengiriman ulang.

RTK: format, Clippy workspace, 5 tes hook, 5 tes aplikasi dan build rilis MSVC lulus.

### P0-03 · Hook CLI nyata

**28 Desember 2026, Windows x64, Claude Code 2.1.358.** Dengan persetujuan pemilik, 10 event hook dipasang hanya di `settings.json` profil uji P0-02. Entri yang sudah ada dipertahankan dan salinan awal disimpan di profil yang sama. Konfigurasi Claude utama dan kredensial tidak dibuka. Empat prompt pendek dijalankan dengan model Haiku dari folder demo melalui `claude -p`. Pencatatan terbatas pada nama event, waktu relatif, kode keluar dan ada tidaknya output.

| Run | Event yang dilaporkan host | Tampilan notch |
| --- | --- | --- |
| Write diizinkan untuk run itu | `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop` | `Working` dengan durasi |
| Write tanpa izin | `UserPromptSubmit`, `PreToolUse`, `PermissionRequest`, `Stop` | `Needs you`, `Write permission · Review in Claude` |
| Dua sesi bersamaan, satu diizinkan dan satu tidak | Gabungan kedua baris di atas | Dua baris terpisah. Sesi pertama berubah dari `Working` ke `Done` sementara sesi kedua tetap menunggu |

- Semua 16 hook yang dilaporkan keluar 0 tanpa output. Pada dua run pertama, selisih `hook_started` ke `hook_response` di stream CLI adalah 25–45 ms untuk delapan hook.
- `SessionEnd` tidak muncul di stream CLI. Kedua baris hilang dari panel setelah proses CLI selesai, sesuai penanganan event tersebut.
- Host menolak Write tanpa izin. Berkas yang diminta tidak dibuat, jadi hook tidak mengubah keputusan izin.
- Setelah penolakan otomatis tidak ada event penyelesaian. Kabar bertahan sampai `Stop`, sekitar 2–3 detik pada dua run.

Belum diuji: Esc saat Claude menulis jawaban, `Notification`, `StopFailure`, Claude Desktop dan batas waktu H04.

**Sesi interaktif, mode izin `auto`.** Pemilik menjalankan dua giliran di terminal. Perekam status notch mencatat `Working` lalu `Done` pada kedua giliran, dan bentuk diam setelah `/exit`. Write disetujui otomatis oleh mode izin sesi (`source: config`, `reasonType: mode`), sehingga host tidak meminta izin dan kabar memang tidak muncul. Dialog izin memerlukan sesi dengan `--permission-mode manual`.

**Sesi interaktif, mode izin `manual`.** Mode diatur lewat flag untuk sesi itu saja. Pemilik meminta satu Write dan menyetujuinya di terminal. Transkrip mencatat persetujuan satu kali oleh pengguna (`user_temporary`, `once`).

| Waktu sejak jendela terbuka | Status notch yang terekam |
| --- | --- |
| 86,9 detik | `Working` |
| 88,8 detik | Kabar izin |
| 91,9 detik | `Working` |
| 93,0 detik | `Done` |
| 104,4 detik | Diam setelah `/exit` |

Berkas yang diminta terdeteksi pada 91,4 detik, setelah persetujuan. Kabar tampil sekali dan hilang tanpa tindakan di Zenlid. Perekam mengambil sampel sekitar setiap 0,2 detik dan menunggu dua sampel yang sama, sehingga angka ini bukan pengukuran latensi H04. Dialog dijawab dalam sekitar tiga detik, jadi `Notification.permission_prompt` yang menyusul belum teramati.

**Izin ditolak di terminal.** Pada sesi `manual` lain, pemilik menolak satu Write. Claude Code mengirim `Interrupt` pada detik 87,7, tanpa `PostToolUse` atau `Stop`. Perekam mencatat kabar pada detik 86,5 dan bentuk diam pada detik 88,1. Berkas yang diminta tidak dibuat, dan prompt berikutnya kembali menampilkan `Working`.

Percobaan Esc saat Claude menulis belum membuktikan apa pun. Kedua cerita selesai dengan `Stop`, dan transkrip tidak memuat penanda penghentian pada giliran itu. `Notification.permission_prompt` juga tidak terkirim, karena dialog dijawab dalam 1,4 detik.

### P0-03 · Subagent dan event terlambat

**28 Desember 2026, Claude Code 2.1.358.** Empat prompt pendek Haiku dijalankan di profil uji. Hook uji tambahan mencatat nama event, ada tidaknya `agent_id`, jenis agen dan nama alat yang dikenal. Isi prompt dan argumen tidak dicatat.

- `PreToolUse`, `PostToolUse`, `PermissionRequest`, `SubagentStart` dan `SubagentStop` dari subagent membawa `agent_id`. Event alat `Agent` milik induk tidak membawanya.
- Versi sebelumnya membuang semua event anak, sehingga izin yang diminta subagent tidak memunculkan kabar. Aktivitas anak yang panjang juga tidak menahan batas 30 menit induk.
- Izin subagent sekarang tampil di kartu induk sampai subagent yang sama melanjutkan alat atau berhenti. Run nyata dengan Write tanpa izin merekam `Working`, kabar, `Working`, lalu `Done`. Run dengan Write diizinkan merekam `Working` lalu `Done`, tanpa `Done` prematur saat subagent selesai.
- Pada kedua run, transkrip anak berada di `<sesi>/subagents/agent-<id>.jsonl` disertai berkas `.meta.json`.

Dalam satu run, `UserPromptSubmit` tidak mengubah notch. Pengukuran sintetis menunjukkan helper lama selalu kehilangan event yang datanya tiba setelah batas 25 ms. Hubungannya dengan run tersebut adalah dugaan. Batas sekarang 250 ms dan hanya terpakai saat data terlambat atau pipe sibuk.

| Kondisi | Hilang sebelum | Hilang sesudah | Median helper sesudah |
| --- | --- | --- | --- |
| Normal | 0 dari 25 | 0 dari 20 | 14 ms |
| 24 proses lain dimulai bersamaan | 0 dari 25 | 0 dari 20 | 33 ms |
| Data terlambat 40 ms | 25 dari 25 | 0 dari 20 | 48 ms |
| Data terlambat 150 ms | Tidak diukur | 0 dari 20 | 157 ms |

Tanpa Zenlid yang berjalan, helper keluar dengan median 13 ms dan maksimum 46 ms pada 20 sampel. Bila host tidak pernah menutup stdin, helper keluar setelah 265–279 ms. Kasus itu dan data yang terlambat melewati target H03 50 ms, yang dipilih agar izin tidak hilang. `zenlid-hook.exe` berukuran 250.368 byte.

### P0-03 · Struktur JSONL sesi

**28 Desember 2026, Claude Code 2.1.358.** Empat transkrip dari run `-p` di atas diperiksa di memori. Yang dicatat hanya nama field, tipe dan jumlah. Isi percakapan tidak ditampilkan atau disalin. [Fixture transkrip](../fixtures/claude-transcript.jsonl) ditulis ulang dengan nilai sintetis.

| Aturan PRD 5.3 | Hasil pada empat berkas |
| --- | --- |
| Lokasi `projects/<proyek>/<sesi>.jsonl` | Sesuai. Nama berkas sama dengan `sessionId` |
| `message.id`, `message.model`, `message.usage`, `timestamp` pada baris `assistant` | Ada di 12 dari 12 baris |
| Satu pesan muncul di beberapa baris | Terjadi sekali di setiap berkas. 12 baris mewakili 8 pesan. Nilai `usage` pada baris ulangan sama |
| Rincian `cache_creation` | Berisi `ephemeral_5m_input_tokens` dan `ephemeral_1h_input_tokens`. Jumlahnya sama dengan `cache_creation_input_tokens` di 12 dari 12 baris |

- Menjumlahkan setiap baris akan menghitung ganda. Menjumlahkan `cache_creation_input_tokens` bersama rinciannya juga menghitung ganda.
- Hanya 12 dari 186 baris berjenis `assistant`. Ada 15 jenis baris, termasuk jenis internal seperti `api-request-blob`. Parser perlu melewati jenis yang tidak dikenal tanpa menyimpan isinya.
- Transkrip mencatat `entrypoint` sebagai `sdk-cli` untuk mode `-p`. Nilai ini di luar daftar `cli`, `desktop` dan `unknown` pada kontrak data. Sesi terminal interaktif tercatat sebagai `cli`. Nilai untuk Desktop dan variabel lingkungan yang terlihat oleh hook belum diketahui.
- Belum teramati: `usage` yang berubah pada pesan yang sama, model `<synthetic>`, folder `subagents`, baris terpotong dan berkas yang mengecil.

## P0-04 · Prototipe notch native

Prototipe memakai data media dan sesi sintetis. Win32 menjalankan message loop yang menunggu pesan dan memakai timer satu kali untuk hover 200 ms dan keluar 400 ms. Direct2D menggambar ke HWND dan DirectWrite merender teks. Window region mengikuti ukuran fisik sehingga sudut bawah dapat ditembus hit test. Ukuran dipisahkan ke `zenlid-core`; crate `windows` hanya dipakai pada target Windows untuk aplikasi. DirectComposition menggambar cincin; bukti gerak dan kelancaran dicatat di P0-05. Host nyata masih tertunda.

| Pemeriksaan pada Windows 11 x64 | Hasil |
| --- | --- |
| `cargo fmt --all -- --check` dan `cargo clippy --workspace --all-targets -- -D warnings` | Lulus tanpa peringatan |
| `cargo test --workspace` (prototipe awal) | Lulus. Smoke test awal membuat HWND dan menggambar tiga bentuk. Tes core memeriksa geometri simulasi pada DPI 96, 120 dan 144. Pengujian bentuk keempat dan empty state dicatat di bawah |
| `cargo build --workspace --release --target x86_64-pc-windows-msvc` | Lulus. `zenlid.exe` 132.608 byte dan `zenlid-hook.exe` 105.472 byte |
| `cargo check --locked -p zenlid-core --target x86_64-unknown-linux-gnu` | Lulus sebagai pemeriksaan kompilasi portabel |
| Jendela terlihat pada DPI 96 | Ukuran aktual 440 × 32, 480 × 72, dan 540 × 304. Pesan klik sintetis memicu perubahan bentuk. Pada ketiganya, `WindowFromPoint` mengenai notch di bawah tengah dan mengenai jendela uji dari proses lain di kedua sudut bawah |
| Fokus | Foreground window tetap sama saat prototipe terlihat dan berpindah bentuk dengan pesan sintetis. `WM_MOUSEACTIVATE` mengembalikan `MA_NOACTIVATE` |

**P0-04 · Empty state Agents, 28 Desember 2026.** Tampilan tanpa sesi mengikuti frame 12: panel 540 × 234 DIP, ring dan dua baris teks terpusat, footer di y=184 DIP. `--empty-preview` membuka panel kosong statis tanpa listener atau instance primer; `--idle-preview` tetap kompak untuk ukur B01. Screenshot release native 96 DPI via Orca menunjukkan layout frame 12; region HWND terukur 540 × 234 px pada offset (11, 0). Header bertuliskan `Demo offline` karena preview terisolasi tanpa listener. Tes core memeriksa skala 144 DPI; startup smoke test menggambar empat bentuk, termasuk `ExpandedEmpty` dengan snapshot Claude kosong. Format, app Clippy, startup test dan build release lulus setelah perubahan preview. `Measure-NotchIdle.ps1 -Seconds 5` valid (enam sampel, nol bentuk tak terduga); ini bukan run B01.

**Cara mereview.** Jalankan executable rilis. Hover membuka panel. Klik kiri memilih halaman, klik kanan menyalakan atau menghapus kabar sintetis. Panel menyediakan **Test demo notice** dan **Exit preview**. Perubahan bentuk masih instan. [README](../README.md) memuat perintah build dan kontrol.

**Konteks untuk melanjutkan.** P0-02 dan P0-03 tetap memiliki pembuktian host yang tertunda. Pada jalur visual, uji klik fisik ke aplikasi lain, timing hover dan keluar, serta skala 125% dan 150% pada Windows. Perpindahan instan di atas adalah keadaan saat uji P0-04. Animasi dibuktikan terpisah di P0-05.

### P0-04 · Skala 125% dan 150%

**28 Desember 2026, Windows 11 x64, monitor utama 1920 × 1080.** Dengan izin pemilik, skala monitor utama diubah sementara melalui antarmuka konfigurasi layar Windows, lalu dikembalikan ke 100%. Monitor kedua tidak diubah.

Uji pertama menemukan bug. Ketika skala berubah saat Zenlid berjalan, notch tetap berukuran lama selama delapan detik pengamatan. Tiga jendela kontrol dengan gaya popup yang sama juga tidak menerima `WM_DPICHANGED`, sedangkan jendela biasa menerimanya. Semua jendela kontrol menerima `WM_DISPLAYCHANGE`. Zenlid sekarang membaca DPI dari monitor pada pesan tersebut dan saat mulai.

| Skala | Tertutup | Kabar | Panel | Posisi judul saat membuka |
| --- | --- | --- | --- | --- |
| 100% | 440 × 32 | 480 × 72 | 540 × 304 | Tetap pada 45 dari 45 sampel |
| 125% | 550 × 40 | 600 × 90 | 675 × 380 | Tetap pada 45 dari 45 sampel |
| 150% | 660 × 48 | 720 × 108 | 810 × 456 | Tetap pada 46 dari 46 sampel |

- Setiap bentuk berada di tengah monitor. Titik di kiri, kanan, bawah dan sudut bawah tidak mengenai notch. Klik sintetis memilih baris yang benar pada ketiga skala.
- Setelah perbaikan, ukuran baru terdeteksi 0,02–0,04 detik setelah skala berubah. Panel yang sedang terbuka ikut menyesuaikan.
- Teks dan cincin digambar pada resolusi tujuan. Tangkapan panel pada 125% dan 150% tidak menunjukkan teks terpotong.

RTK: format, Clippy workspace, 6 tes aplikasi dan build rilis MSVC lulus.

**Monitor utama.** Pemilik menetapkan notch hanya muncul di monitor utama ([K20](KEPUTUSAN.md#28-desember-2026)). Pada PC dengan dua monitor, jendela notch dipindahkan paksa ke monitor kedua. Notch kembali ke tengah monitor utama setelah pesan perubahan layar dan juga ketika panel dibuka. Belum diuji: klik dan hover fisik, penukaran monitor utama di pengaturan Windows, pencabutan monitor serta skala berbeda di dua monitor.

**P0-04 / W01 · Posisi release pada dua monitor aktif.** Tanpa mengubah pointer atau fokus, `--idle-preview` release dibuat saat Windows melaporkan `DISPLAY1` sebagai utama (1920 × 1080) dan `DISPLAY2` sebagai monitor kedua di (−1080, −348). `Screen.FromHandle` menempatkan HWND pada `DISPLAY1`, bounds 679,0 berukuran 562 × 326; foreground tidak berubah. Preview uji ditutup. Ini bukti posisi jendela pada susunan monitor saat ini, bukan uji pencabutan atau pertukaran monitor.

**P0-04 · Navigasi kabar izin, 28 Desember 2026.** Pada rilis Windows x64 di 96 DPI, kabar demo muncul tanpa mengganti tab Music. Klik banner membuka Agents, menyorot sesi yang menunggu, dan tidak mengubah antrean. Cuplikan banner sebelum dan sesudah klik identik. Smoke test native memastikan tambahan sesi di belakang tidak membatalkan klik, sedangkan perubahan sesi teratas membatalkannya pada banner demo dan Claude serta pada notch Claude tertutup. Klik baru berhasil membuka Agents. Tidak ada akun yang dipanggil atau keputusan izin dari Zenlid. RTK: format, Clippy, tujuh tes aplikasi, build rilis dan smoke test lulus; preview keluar 0.

**P0-04 · Gulir saat daftar menyusut, 28 Desember 2026.** Pada pratinjau rilis 96 DPI dengan empat sesi Claude sintetis, dua setengah langkah setelah jeda 320 ms tidak bergabung dengan input lama. Gulir balik dari batas halaman langsung kembali ke halaman sebelumnya. Ketika `SessionEnd` menyisakan tiga sesi dalam gestur yang sama, panel tetap di Agents; gulir baru setelah jeda dapat membuka Music. Dua percobaan awal tidak memenuhi pemeriksaan kepemilikan area cuplikan; pada percobaan lengkap semua titik sampel milik preview. Preview ditutup. Uji memakai `WM_MOUSEWHEEL` sintetis, bukan roda fisik atau touchpad.

RTK: format, Clippy, 10 tes aplikasi, build rilis MSVC dan smoke test lulus. Tes jam simulasi memeriksa batas jeda 249/250 ms, perpindahan area gulir dan pembalikan arah pada kedua ujung daftar.

**P0-04 · Header panel, 28 Desember 2026.** Pada rilis Windows x64 96 DPI, klik ikon audio demo membuka Music dengan kabar izin tetap terlihat. Klik banner kembali ke Agents. Cuplikan judul, tombol Unpin dan banner identik sebelum dan sesudah navigasi ketika prioritas sama. Perbandingan awal yang mengambil cuplikan tombol sebelum permintaan masuk ikut membandingkan warna latar baris yang berubah saat prioritas berpindah.

Pada profil Claude sintetis, angka di samping Agents berubah dari 0 ke 4, tetap 4 saat halaman kedua hanya memuat satu baris, lalu turun ke 3 setelah `SessionEnd`. Area ikon audio tidak menampilkan tombol atau mengubah tab di profil itu. Smoke test juga membatalkan klik yang dimulai pada ikon dan dilepas pada tab Music. RTK: format, Clippy, 10 tes aplikasi, build rilis MSVC dan smoke test lulus. Kedua preview ditutup. Tidak ada pemutaran atau pembacaan audio PC.

**P0-04 / U05 · Kontras tinggi, 28 Desember 2026.** Notch membaca `COLOR_WINDOW`/`COLOR_WINDOWTEXT` dan `COLOR_HIGHLIGHT`/`COLOR_HIGHLIGHTTEXT` saat Windows melaporkan tema kontras. Renderer melepas tekstur cincin lama kalau palet berubah. Uji jendela native 96 DPI memakai build sementara dengan sumber palet sintetis: pesan perubahan warna dan tema mengganti palet terang → gelap → normal. Sampel piksel memeriksa latar, pin dan tab aktif; cuplikan juga menunjukkan label izin dan panel Music tetap terbaca tanpa warna agen. Preview ditutup dan pengaturan Windows tidak diubah. Pemilihan tema melalui Settings dan skala teks besar belum diuji.

RTK: format, Clippy, 11 tes aplikasi, build MSVC dan smoke test rilis lulus. Build sementara hanya mengganti sumber palet untuk pengujian dan bukan executable rilis.

**P0-04 / U05 · Judul panjang, 28 Desember 2026.** Tes DirectWrite memastikan judul pendek tidak dipotong dan judul panjang tetap satu baris pada lebar notch tertutup (127 DIP) dan panel Music (386 DIP). Pada jendela native 96 DPI, build uji sementara dengan judul sintetis memperlihatkan elipsis di kedua lebar. Judul tidak menimpa jam, kartu agen, atau keterangan lagu. Preview ditutup. RTK: format, Clippy, 12 tes aplikasi, build rilis MSVC dan smoke test lulus. Pengaturan skala teks Windows tidak diubah.

**P0-04 / W03 · Pemulihan renderer, 28 Desember 2026.** Smoke test native menyuntikkan `D2DERR_RECREATE_TARGET`, `DXGI_ERROR_DEVICE_REMOVED` dan `DXGI_ERROR_DEVICE_RESET`: renderer lama dilepas, gambar berikutnya menunggu percobaan ulang, dan penyembunyian membatalkan percobaan ulang. Pada build uji sementara dengan jendela tampil di 96 DPI, timer Windows membangun ulang renderer setelah setiap galat sintetis. Cuplikan isi Music dan banner tetap sama, dan tombol Unpin tetap sama setelah kembali ke Agents. Tidak ada reset GPU, sleep atau restart Explorer nyata; waktu pemulihan tidak diukur. RTK: format, Clippy, 12 tes aplikasi, build rilis MSVC dan smoke test lulus. Preview uji ditutup.

**P0-04 / W03 · Suspend dan resume, 28 Desember 2026.** Smoke test native memasukkan notifikasi daya sintetis. Notch tetap tersembunyi saat mendapat kabar layar menyala sebelum resume, dan saat sistem bangun otomatis dengan layar masih mati. Setelah layar menyala, tab Music tersimpan dan hanya permintaan yang belum selesai muncul. Pada build rilis 96 DPI, notch yang dipindahkan saat tersembunyi kembali ke posisi awal di monitor utama tanpa mengambil fokus. Kabar yang sudah dihapus tidak muncul lagi. Alat ukur 5 detik yang diinterupsi mencatat `system_suspend`, menolak seri, dan menutup preview.

RTK: format, Clippy offline, 12 tes aplikasi, build rilis MSVC dan smoke test lulus. Tidak ada sleep fisik, perubahan pengaturan daya atau pengukuran baseline.

**P0-04 / W03 · Pemulihan setelah taskbar dibuat ulang, 28 Desember 2026.** Pada rilis Windows x64 96 DPI, jendela uji yang sengaja digeser dan dilepas dari topmost kembali ke posisi asal di monitor utama setelah menerima pesan `TaskbarCreated`. HWND tetap sama, notch tidak mengambil fokus, dan cuplikan Music serta banner izin tidak berubah. Pesan yang sama saat suspend tidak membuat notch terlihat. Peluncuran executable kedua setelah resume memakai ulang HWND utama, dan pin tetap tersimpan. Preview keluar 0. RTK: format, Clippy, 12 tes aplikasi, build MSVC dan smoke test lulus. Pesan dikirim ke HWND Zenlid saja; proses Explorer tidak direstart.

**P0-04 / U04 · Drag dan banner baru, 28 Desember 2026.** Pada smoke test native, sebuah permintaan demo masuk saat tombol pada banner ditekan. Pointer keluar, melepas di atas Music dan kembali. Setelah kembali, panel tetap Expanded di tab Music, kedua permintaan tetap tertunda, dan tidak ada klik lama yang dipulihkan. Klik baru pada banner membuka Agents. Hasil ini sesuai aturan U04; bukan aksi menyetujui atau menolak izin.

RTK: format seluruh workspace, Clippy `zenlid-app`, 12 tes aplikasi, build rilis MSVC dan smoke test executable rilis lulus. Tidak ada perubahan kebijakan, perubahan profil Claude atau pengukuran panjang.

**P0-04 / U02 · Hit testing bentuk kompak, 28 Desember 2026.** Di HWND rilis yang sebenarnya, enam titik diperiksa tanpa mengubah posisi pointer atau fokus: tengah dan sisi atas mengenai notch; dua sudut bawah transparan melewati HWND; tengah sisi bawah mengenai notch. Kanvas jendela 562 × 326 piksel; area kompak berada pada (61, 0) dan berukuran 440 × 32 piksel. Ini konfirmasi `WindowFromPoint` di desktop saat ini, bukan bukti bahwa setiap aplikasi latar memproses input identik atau uji klik mouse fisik.

## P0-05 · Animasi bentuk notch

**Efek animasi dinonaktifkan, 28 Desember 2026.** Smoke test native pada build rilis Windows memasukkan perubahan preferensi langsung ke aplikasi tanpa mengubah pengaturan sistem. Saat rotasi kartu dihentikan pada 40 ms (kartu lama terbaca), kartu lama tetap tampil; pada 140 ms (teks kosong) dan 200 ms (kartu baru terbaca), kartu baru tetap tampil. Tidak ada rotasi atau timer kartu tertinggal. Mengaktifkan kembali animasi memulai jeda baca baru. Saat panel sedang bergerak, mematikan efek menyelesaikan ukuran langsung; permintaan izin tetap tampil. Smoke test juga menjalankan renderer sebelum dan sesudah perubahan. Broadcast dari pengaturan Windows nyata dan laju present tidak diukur dalam uji ini.

RTK: format, Clippy, tujuh tes `zenlid-app`, build rilis MSVC dan smoke test executable rilis lulus.


Model pegas teredam di `zenlid-core` memakai response 0,38 detik dan damping 0,82 sesuai token desain. Perubahan target meneruskan posisi dan kecepatan dari target lama sampai waktu perubahan. App Windows menjadwalkan frame lewat timer sekali jalan selama pegas aktif, mengikuti refresh yang dilaporkan mode tampilan. Saat pegas stabil, timer frame berhenti dan thread UI kembali menunggu pesan. Ukuran piksel yang sama tidak memasang ulang window region. Saat efek animasi Windows mati, bentuk langsung berpindah sesuai preferensi Windows.

| Pemeriksaan | Hasil |
| --- | --- |
| `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings` | Lulus |
| `cargo test --locked --workspace` | Lima tes lulus, termasuk kesetaraan posisi simulasi 60/100/165 Hz dalam 0,1 DIP dan kontinuitas saat target berubah pada 120 ms |
| `cargo build --locked --workspace --release --target x86_64-pc-windows-msvc` | Lulus. `zenlid.exe` 143.872 byte |
| Prototipe terlihat pada Windows 11, DPI 96, mode tampilan 165 Hz | Input sintetis mengubah Compact ke Notice lalu ke Expanded saat bergerak. Tercatat 18 dan 50 bentuk berbeda pada dua jendela sampling, dengan 68 pemeriksaan hit test yang konsisten selama gerak. Anchor tengah atas stabil, foreground tetap, dan geometri akhir stabil selama 250 ms pengamatan |

Sampling di atas mengamati perubahan geometri HWND. Interval present, persentil frame, dan konsumsi sumber daya idle belum diukur. Efek Windows aktif pada uji desktop ini. Jalur pindah langsung tercakup oleh smoke test, sedangkan perubahan pengaturan Windows dari aktif ke mati belum diuji langsung. Uji 125% dan 150%, dua monitor, klik fisik dan penilaian kelancaran pemilik masih tertunda.

**Konteks untuk melanjutkan.** Ulangi uji visual sesuai [panduan P0-04/P0-05](FASE-0.md#p0-04-dan-p0-05--bentuk-dan-gerak). Gunakan [protokol P0-06](PERFORMA.md) untuk interval present dan baseline RAM serta CPU. Prototipe masih memakai data sintetis.

**Satu instance pada sesi Windows.** `zenlid-app::instance` menjaga satu preview untuk pengguna pada sesi Windows yang sama. Mutex bertahan selama proses utama. Saat executable dibuka lagi, peluncur kedua mencari HWND dengan penanda pengguna yang cocok, meminta panel yang ada dibuka, lalu keluar. Pada uji dua peluncuran hampir bersamaan di Windows, satu jendela bertahan dan membuka panel sambil mempertahankan fokus foreground. Tes unit juga memverifikasi mutex tersedia lagi setelah handle terakhir ditutup. Format, Clippy, enam tes dan build rilis lulus. Ukuran executable ini 152.576 byte. Mulai run P0-06 berikutnya dari awal bila mengukur build ini.

**Renderer dan jam lokal.** `zenlid-app::render` sekarang memakai Direct3D 11 dengan dukungan BGRA, swap chain dua buffer premultiplied alpha, Direct2D dan DirectWrite, lalu menampilkan hasil lewat DirectComposition. Buffer menampung panel dan margin gerak sehingga ukuran per frame tidak mengalokasikan kembali buffer. `zenlid-app::clock` membaca waktu lokal Windows dan memperbarui jam pada batas menit. Panel juga menampilkan tanggal. Jam tidak menambah loop gambar aktif saat diam.

Pada rilis Windows x64, piksel prototipe terlihat melalui DirectComposition dan piksel teks jam berubah saat menit berganti. Uji geometri ulang di 165 Hz dan DPI 96 mencatat 67 pemeriksaan hit test yang konsisten, anchor stabil, dan foreground tetap sama saat target bentuk diubah. Format, Clippy, tujuh tes dan build rilis lulus. Ukuran `zenlid.exe` kini 158.208 byte. Hasil GPU/CPU dan RAM dari renderer sebelumnya tidak dipakai untuk build ini. Uji lintas DPI, fallback grafis dan interval present aktual tetap perlu dibuktikan.

**Rotasi dan perhatian beberapa sesi sintetis.** Kartu Codex, Claude, dan Antigravity tampil bergantian setelah jeda baca 4 detik, dengan transisi 320 ms. Panel Agents menyediakan **Request** dan **Clear** per sesi. Kabar tertua tetap di depan, tab terbuka dipertahankan, dan rotasi berhenti saat kabar masih tertunda atau panel terbuka. Preferensi animasi Windows menentukan apakah rotasi otomatis aktif. Jalur IPC demo tetap terbatas ke sesi Claude, sementara seluruh sesi demo dapat dipicu dari panel.

Tes core memakai skenario `interrupt-motion` dari fixture dan memeriksa deduplikasi, urutan antrean serta batas pergantian teks. Pada executable rilis, warna kartu tampil sesuai urutan dan piksel zona media tetap identik selama dua perpindahan. Uji desktop memicu Antigravity dari panel, menambahkan Claude melalui helper, menghapus Antigravity dan memastikan Claude maju sampai antrean kosong. Format, Clippy, 15 tes dan build rilis lulus. `zenlid.exe` berukuran 245.760 byte. Tangkapan aktual panel demo tersimpan lokal di `target/zenlid-demo-sessions.png`.

**P0-05 / X03 · Pilihan dan pin kartu demo.** Pada build rilis Windows x64, klik sintetis memilih Claude lalu menyematkan Antigravity. Dua permintaan berurutan menempatkan Codex di depan Claude. Setelah keduanya dihapus, indikator pilihan kembali ke Antigravity. Sesudah panel ditutup selama satu interval rotasi dan dibuka lagi, Antigravity tetap tersemat. Tombol **Unpin** melepas pin. Pemeriksaan piksel hanya mencakup jendela uji. Proses keluar dengan kode 0.

Format, Clippy, 18 tes `zenlid-core` dan `zenlid-app` serta build rilis MSVC lulus lewat RTK. Tes core mencakup pemindahan pin saat ada permintaan dan urutan rotasi setelah pin dilepas. Klik fisik saat transisi dan pengaturan pengurangan gerak Windows belum diuji pada run ini. Pin hanya berlaku selama preview sintetis berjalan.

**P0-05 / X03 · Roda mouse dan klik selama rotasi, 28 Desember 2026.** Pesan mouse sintetis ke jendela rilis Windows x64 memindahkan kartu maju dan mundur, termasuk dua input setengah langkah dan perpindahan dari kartu pertama ke terakhir. Pin dan permintaan tertunda menahan perpindahan. Roda di luar daftar memindahkan tab. Menekan **Pin** lalu melepas di **Request** tidak memicu keduanya.

Menahan klik dari Codex sampai pergantian otomatis selesai tetap membuka Codex. Saat kedua label tidak terlihat, panel menampilkan **Choose a session** tanpa pilihan sampai baris diklik. Kedua proses uji keluar dengan kode 0. Format, Clippy, 20 tes `zenlid-core` dan `zenlid-app` serta build rilis MSVC lulus melalui RTK. Pengiriman roda fisik ke jendela pasif bergantung pada pengaturan Windows dan belum diuji.

**P0-05 · Cincin aktivitas, 28 Desember 2026.** Cincin memakai visual DirectComposition terpisah dengan 48 posisi sudut per putaran 1,6 detik. Jadwal 30 langkah per detik tidak memerlukan timer gambar tambahan di thread UI. Lihat [pengulangan animasi DirectComposition](https://learn.microsoft.com/en-us/windows/win32/api/dcompanimation/nf-dcompanimation-idcompositionanimation-addrepeat).

Pada rilis Windows x64 di 96 DPI, perbandingan dua cuplikan bagian dalam notch tertutup menunjukkan 174 piksel berubah, semuanya di area cincin. Delapan sampel area cincin di header menunjukkan delapan gambar berbeda saat aktif, satu gambar saat menunggu izin, lalu delapan setelah izin demo dihapus. Pratinjau Claude sintetis menunjukkan area statis sebelum `UserPromptSubmit`, bergerak saat bekerja dan statis sesudah `Stop`. Dua area sampel pada `--idle-preview` juga statis. Ketiga proses keluar dengan kode 0.

Format, Clippy, lima tes `zenlid-app` dan build rilis MSVC lulus lewat RTK. Sampel visual singkat ini tidak mengukur laju present aktual atau beban B02. Perubahan efek animasi Windows dan DPI fisik lain belum diuji untuk cincin.

**P0-05 · Interval present di 165 Hz, 28 Desember 2026.** Pengukuran memakai salinan sementara dari sumber yang sama, ditambah pencatat waktu `Present` dan `GetFrameStatistics`. Salinan itu tidak masuk repo. Pesan mouse sintetis membuka dan menutup panel pada Windows 11 x64, 96 DPI, dengan data demo. Satu refresh pada 165 Hz adalah 6,06 ms.

Jadwal lama menghitung frame berikutnya dari waktu bangun terakhir, sehingga keterlambatan timer menumpuk. Jadwal baru melangkah dari waktu yang direncanakan dan mulai dari awal gerakan. Setelah jeda lebih dari satu interval, jadwal lanjut dari saat itu tanpa mengejar frame.

| 230 ms pertama gerakan | p50 (ms) | p95 (ms) | p99 (ms) | Maksimum (ms) | Refresh terlewat |
| --- | --- | --- | --- | --- | --- |
| Buka, lama, 30 kali | 6,43 | 8,73 | 12,14 | 12,38 | 118 dari 742 (15,9%) |
| Buka, baru, 20 kali | 6,10 | 8,07 | 12,09 | 12,46 | 39 dari 561 (7,0%) |
| Tutup, lama, 30 kali | 6,49 | 7,15 | 8,26 | 9,45 | 58 dari 869 (6,7%) |
| Tutup, baru, 20 kali | 6,07 | 6,97 | 7,58 | 11,89 | 10 dari 601 (1,7%) |

- Dua putaran bergantian dengan 10 siklus per versi memberi arah yang sama untuk jadwal tanpa hanyut. Mengunci jadwal ke waktu refresh DWM tidak memberi hasil yang lebih baik secara konsisten, sehingga tidak dipakai.
- Frame setelah 230 ms dikecualikan. Pada ekor pegas, ukuran piksel sering tidak berubah dan Zenlid sengaja tidak menggambar.
- Sisa saat membuka sekitar dua refresh per gerakan. Interval pertama masih bermedian 8,0 ms. Penyebabnya belum dipastikan.
- `--idle-preview` menghasilkan nol present selama 8 detik. Pratinjau Claude yang sedang bekerja menghasilkan enam present dalam 6 detik, sesuai pembaruan durasi per detik. Putaran cincin tidak menambah present dari Zenlid.

RTK: format, Clippy workspace, 6 tes aplikasi dan build rilis MSVC lulus. Belum diukur: 60 dan 100 Hz, dua monitor, DPI lain, beban sistem tinggi dan penilaian kelancaran oleh pemilik.

**P0-05 · Gerak isi saat panel membuka, 28 Desember 2026.** Pemilik menilai animasi 165 Hz mulus, tetapi isi panel terlihat bergerak miring saat hover. Rekaman layar pada 96 DPI membenarkannya: judul bergeser 51 px ke kiri selama panel turun, karena isi menempel ke tepi kiri jendela yang melebar.

Jendela sekarang berukuran tetap. Region dan gambar mengikuti pegas, sedangkan isi memakai posisi bentuk tujuan. Percobaan yang tetap memindahkan jendela setiap frame menyisakan getaran 1–4 px, karena perpindahan jendela dan present tidak serempak.

| Pemeriksaan pada build rilis | Hasil |
| --- | --- |
| Judul saat membuka, 4 kali | Posisi tetap pada 161 dari 165 sampel. Empat sampel lain diambil ketika huruf awal masih tertutup tepi bentuk |
| Teks saat menutup, 4 kali | Posisi tetap pada 197 dari 197 sampel |
| Klik tembus | Titik di kiri, kanan, bawah dan sudut bawah tidak mengenai notch pada bentuk tertutup dan panel |
| Input sintetis | Pilih baris, Pin, roda, tab, klik saat bergerak, kabar dan Exit preview berfungsi |

Region sebelumnya satu piksel lebih pendek dari gambar di tepi bawah dan sudah disamakan. `Measure-NotchIdle.ps1` kini membaca ukuran region karena ukuran jendela tidak lagi mewakili bentuk; pemeriksaan alat 5 detik lulus. RTK: format, Clippy workspace, 6 tes aplikasi dan build rilis MSVC lulus. Interval present belum diukur ulang pada build ini. Pemilik menyetujui hasil gerak setelah perbaikan. Dua monitor masih tertunda.

**Konteks ukur.** `Measure-NotchIdle.ps1` membuka `--idle-preview` sehingga beban B01 memakai jam dan tampilan tanpa sesi serta tanpa audio sintetis. Pemeriksaan 6,051 detik pada build ini mencatat tujuh sampel tertutup dan memverifikasi pemilik pipe. Ini pemeriksaan alat, belum baseline. Rotasi aktif memerlukan skenario pengukuran terpisah.

**Visibilitas fullscreen dan layar mati.** `zenlid-app::visibility` memakai event foreground dan perubahan geometri thread foreground. Cabang fullscreen memeriksa jendela tanpa caption yang menutupi monitor notch. Jendela biasa dengan caption dikecualikan. Notifikasi `GUID_SESSION_DISPLAY_STATUS` menahan notch saat layar mati. Selama tertahan, timer jam, hover dan rotasi berhenti, serta event demo tetap diterima. Setelah muncul kembali, notch mempertahankan tab dan kabar yang tertunda.

Smoke test native menyembunyikan jendela uji, memasukkan kabar saat tersembunyi lalu memverifikasi bahwa bentuk Notice kembali tanpa menjadi foreground. Tes unit mencakup cakupan monitor termasuk koordinat negatif serta dekode status layar mati, menyala dan redup. Format, Clippy, 17 tes, build Windows x64 dan smoke test executable rilis lulus. `zenlid.exe` berukuran 249.856 byte. Uji fullscreen yang mengandalkan aktivasi jendela eksternal belum konsisten karena foreground berpindah atau fixture gagal memperoleh foreground. Layar mati fisik, dua monitor dan pencabutan monitor belum diuji. [Referensi Windows untuk status layar sesi](https://learn.microsoft.com/en-us/windows/win32/power/power-setting-guids)

**P0-04 / U01 · Tenggat hover, 28 Desember 2026.** Smoke test pada HWND asli memakai jam simulasi: pada 199/399 ms bentuk belum berpindah, pada 200/400 ms target berubah. Pointer keluar sebelum pembukaan dan masuk kembali sebelum penutupan membatalkan timer; pesan dari timer yang dibatalkan tidak memicu transisi. Pemutakhiran tata letak yang tidak mengubah posisi relatif pointer mempertahankan tenggat. Klik sintetis di sisi kiri membuka Music tanpa menunggu hover.

Pada build rilis 96 DPI, uji singkat dengan input dan pesan `WM_DISPLAYCHANGE` sintetis menghasilkan bentuk 440 × 32 → 540 × 304 → 440 × 32 tanpa mengambil fokus. Dua pemeriksaan awal memakai waktu tunggu yang terlalu pendek untuk memastikan spring sudah berhenti; salah satunya membaca tinggi 307 piksel. Hasil ini membuktikan keadaan akhir, bukan latensi fisik atau frame time. Pengaturan layar tidak diubah dan preview keluar 0. RTK: format, Clippy, tujuh tes aplikasi, build MSVC dan smoke test executable rilis lulus.

## P0-06 · Baseline diam prototipe

Run awal memakai rilis x64 tanpa debugger pada Windows 11 23H2 (22631.4169), Ryzen 5 5500 dengan 12 prosesor logis, RTX 3050 dengan driver 32.0.16.1714, sekitar 16 GiB RAM dan mode daya High performance. Prototipe menampilkan data sintetis statis dalam bentuk tertutup. Run ini mengukur komponen utama sebelum penerima hook tersedia, sehingga belum memvalidasi O01.

[`tools/Measure-NotchIdle.ps1`](../tools/Measure-NotchIdle.ps1) mengambil satu sampel setiap detik dari `Process / Working Set - Private`, memeriksa ID proses, dan membaca waktu CPU kumulatif. Skrip juga memeriksa apakah bentuk tertutup terus terlihat pada setiap sampel. Uji alat selama tujuh detik menghasilkan delapan sampel yang valid. Uji singkat ini membuktikan alat pengambil data berfungsi.

| Run | Sampel parsial | Hasil |
| --- | --- | --- |
| `B01-static-01` | 289 sampel dalam 288 detik | Enam sampel di luar bentuk tertutup. Run dihentikan untuk memulai run independen |
| `B01-static-02` | 35 sampel dalam 34 detik | Dua sampel di luar bentuk tertutup. Proses preview sudah tidak berjalan saat pemeriksaan berikutnya |

Kedua seri disimpan lokal dalam `%TEMP%/zenlid-p006-b01-static-01/samples.csv` dan `%TEMP%/zenlid-p006-b01-static-02/samples.csv`. Keduanya tidak memenuhi jendela 60 menit sehingga [benchmark.csv](benchmark.csv) belum diisi. Build lokal berbasis `27c9f12` dengan perubahan P0-04/P0-05 belum dikomit. SHA-256 executable yang diukur adalah `83fa21b3c6df16da8bff274f1e09bca219592f2afb8e3953f16209df87ebd7b7`.

**Run lanjutan.** Pemilik menyetujui `B01-static-03`. Sampel dan ringkasan run disimpan di `%TEMP%/zenlid-p006-b01-static-03`. Pencatat lokal menambahkan data ke `benchmark.csv` hanya jika seri memenuhi syarat pengukuran.

**Konteks untuk melanjutkan.** Jalankan `tools/Measure-NotchIdle.ps1 -OutputDirectory <direktori baru>` saat notch dapat dibiarkan tertutup selama satu jam. Skrip memulai preview baru, menghentikan run saat bentuk tertutup hilang atau proses keluar, dan menulis ringkasan parsial bila sudah ada sampel.

**Hasil B01-static-03.** Seri tidak memenuhi kondisi pengukuran. Jumlah sampel 270, sampel di luar bentuk tertutup 1, dan jeda maksimum 1.05 detik. Data tidak dimasukkan sebagai baseline B01.
**Hasil B01-static-04.** Pengukuran berhenti otomatis pada 459 detik karena satu sampel keluar dari bentuk tertutup. Dari 460 sampel, 459 sampel sebelumnya tertutup dan sampel terakhir tidak tertutup. Seri tidak memenuhi syarat baseline B01. Tercatat jeda maksimum 1,087 detik, private working set akhir 13.930.496 byte, median 13.459.456 byte dan p95 13.737.984 byte pada jendela terakhir. CPU jendela tersebut 0,01085% dari mesin (12 prosesor logis). DPI 96. Build SHA-256 `0e29fbb5145e53eebb9aa4152e1851509dfd3b4e32721dafeb3962b77117b06f`. Data parsial tidak dimasukkan sebagai baseline. Alat ukur lama meninggalkan proses preview yang dibukanya tetap berjalan setelah pengukuran berhenti; panel yang terlihat berasal dari preview itu. `tools/Measure-NotchIdle.ps1` kini menutup proses miliknya pada jalur keluar pengukuran. Smoke check cleanup 5 detik menghasilkan 6 sampel tertutup dan exit 0; tidak ada proses `zenlid.exe` tersisa. Ini bukan pengukuran baseline.
**Hasil B01-static-05.** Pengukuran berhenti otomatis pada 155,06 detik setelah satu sampel tidak lagi tertutup. Seri tidak memenuhi syarat baseline B01. Tercatat 156 sampel, jeda maksimum 1,075 detik, private working set akhir 14.835.712 byte, median 14.241.792 byte dan p95 14.516.224 byte pada jendela terakhir. CPU jendela tersebut 0,02267% dari mesin (12 prosesor logis). DPI 96. Data parsial tidak dimasukkan sebagai baseline. Tidak ada uji 60 menit lanjutan yang dijalankan.
**Hasil B01-static-06.** Run valid selama 3.600,05 detik dengan 3.601 sampel tertutup dan jeda maksimum 2,212 detik. Private working set pada akhir run 6.451.200 byte; median lima menit terakhir 6.213.632 byte, p95 6.692.864 byte dan puncak seluruh run 14.495.744 byte. CPU rata-rata lima menit terakhir 0,01779% dari 12 prosesor logis. DPI 96. Hasil berada di bawah ambang B01 untuk run ini. Ini run valid pertama dari tiga; B01 belum dinyatakan selesai. Status listener tidak diverifikasi pada run ini; hasil tidak membuktikan O01.
**Hasil B01-static-07.** Run berikutnya berhenti pada 12,04 detik setelah satu dari 13 sampel tidak lagi memenuhi pemeriksaan visible-compact. Private working set akhir 14.548.992 byte; median 14.356.480 byte dan p95 14.548.992 byte. CPU jendela terukur 0,07569% dari 12 prosesor logis. Seri tidak valid dan tidak dihitung sebagai run B01. Log hanya menyimpan boolean keadaan jendela, jadi tidak membedakan apakah penyebabnya tersembunyi atau berubah ukuran. Cleanup berhasil; tidak ada proses `zenlid.exe` yang tertinggal.
Diagnostic 20 detik dengan logging ukuran dan visibilitas baru menghasilkan 21 sampel visible-compact, exit 0, dan tidak meninggalkan proses. Diagnostic ini tidak dihitung sebagai run B01.
**Perbaikan mode ukur setelah B01-static-05.** `--idle-preview` kini mengabaikan pesan hover, klik kiri/kanan dan perintah buka panel agar pengukuran tidak berubah menjadi keadaan terbuka akibat input. `cargo +stable-x86_64-pc-windows-msvc fmt --all -- --check`, `cargo +stable-x86_64-pc-windows-msvc test --locked -p zenlid-app` (4 tes unit dan 1 smoke test), serta build rilis target MSVC lulus. Uji native pesan mouse sintetis mempertahankan ukuran 440 × 32 selama 350 ms dan proses uji ditutup. Run 60 menit pertama setelah perbaikan dicatat sebagai B01-static-06; hasilnya satu run lulus dari tiga yang dibutuhkan.

**Build dengan listener demo.** Uji alat selama 7,045 detik menghasilkan delapan sampel tertutup. Alat memverifikasi PID pemilik pipe sama dengan PID preview sebelum mulai mengukur. Private working set akhir uji singkat 13.672.448 byte. Angka ini belum merupakan baseline. Run `B01-demo-pipe-01` menggunakan build SHA-256 `c3228cb1593c7e792515a93abfe63162a2de4b5582ef4375774d2433f0609b01` dan menyimpan sampel di `%TEMP%/zenlid-p006-demo-pipe-01`.

**Hasil B01-demo-pipe-01.** Seri tidak memenuhi syarat baseline. Sampel yang tersedia 163 dalam 162.0 detik. CSV benchmark tidak diisi.

**Yang belum terbukti.** B01 membutuhkan run berulang. Listener yang tersedia masih sintetis, sehingga O01, B02/B03 serta O02–O06 belum tervalidasi. Interval present p50/p95/p99 masih tertunda. PresentMon tidak tersedia dan sesi ini tidak memiliki hak Administrator atau Performance Log Users untuk mulai merekam ETW lintas proses. [Dokumentasi hak sesi ETW](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-starttracew)

**P0-06 · Awal batch B01, 28 Desember 2026, 06.49 WIB.** Repo `1687438`, rilis x64 SHA-256 `2ed8d928fdd342db1aa5a054ee57145cd5d8c60b2f904cc33bfd2561a24de332`. Windows 11 Pro 22631.4169, Ryzen 5 5500 (12 prosesor logis), RAM terlihat 16.644.132 KiB, RTX 3050 driver 32.0.16.1714, 1920 × 1080 pada 165 Hz, daya High performance. `Measure-NotchIdle.ps1 -Seconds 3600 -RequireDemoListener` dijalankan melalui RTK. Lima sampel pertama mencatat bentuk tertutup 440 × 32 piksel. Ini bukti awal pencatatan, bukan hasil B01 atau O01.

**P0-06 · Batch berhenti pukul 06.50 WIB.** Pada detik 52,039, sampel ke-53 menunjukkan jendela tidak terlihat walaupun bentuknya masih 440 × 32. PID listener terverifikasi, DPI 96. Penyebab tersembunyi tidak terekam pada build ini. Batch selesai tanpa run valid dan tanpa preview tersisa. Tidak ada angka dari seri ini yang masuk `benchmark.csv`.

**P0-04 / W02 dan P0-06 · Diagnostik interupsi, 28 Desember 2026.** Uji native memeriksa langsung jendela tanpa bingkai pada monitor utama 1920 × 1080 dan monitor kedua 1080 × 1920 di koordinat (−1080, −348). Detektor hanya menganggap layar penuh pada monitor utama sebagai alasan sembunyi. Jendela yang satu piksel lebih pendek tidak memicu detektor. Windows tidak memberi fokus ke jendela uji eksternal; jalur event foreground nyata belum terbukti. Smoke test memeriksa penanda layar penuh, daya layar mati, keduanya dan penghapusan penanda saat notch kembali, tanpa mengubah daya monitor.

Pada build rilis `5df7b9a256eb44a88d92228f1d9c11bcd533f9e4ab889254c50999bc784b6515`, menyembunyikan jendela uji dari luar menghasilkan `hidden_unknown` dan seri tidak valid. Uji normal lima detik menghasilkan enam sampel tertutup, listener terverifikasi dan alasan kosong. Kedua proses dibersihkan. Ini pemeriksaan alat, bukan baseline. RTK: format, Clippy, tujuh tes `zenlid-app` dan build rilis MSVC lulus.

**P0-06 · Pembersihan alat ukur saat persiapan gagal.** Pada Windows PowerShell 5.1 melalui RTK, `Measure-NotchIdle.ps1` menyelesaikan uji 5 detik dengan enam sampel dan listener terverifikasi. Jika listener dimiliki proses uji lain atau `Get-Counter` memberikan galat sintetis, alat menolak run sebelum sampel pertama dan menutup preview yang dibuatnya. Jika preview sudah terbuka, alat menolak run tanpa menutup preview itu. Uji sembunyi dari luar mempertahankan `summary.json` parsial dengan alasan `hidden_unknown`, lalu menutup preview. Tidak ada proses uji yang tertinggal. Ini verifikasi alat, bukan baseline; aplikasi tidak diubah.

## Salin bagian ini untuk setiap pelaksanaan

**Run ID, tanggal, zona waktu, commit dan penguji** —  
**Windows build, CPU, jumlah prosesor logis, GPU, driver dan RAM** —  
**Monitor, Hz aktif, resolusi, skala dan mode daya** —  
**Versi Rust, CLI, Desktop dan tipe paket tanpa identitas** —  
**Profil uji terisolasi terverifikasi** —

| Uji data | Hasil | Catatan |
| --- | --- | --- |
| Jumlah percobaan, exit dan keberadaan laporan | — | — |
| CLI interaktif, probe dan Desktop, meter 5 jam serta mingguan | — | — |
| Reset sumber dan reset lokal | — | — |
| Penghitung sebelum dan sesudah, keterbatasan resolusi | — | — |
| Durasi median, terburuk dan memori puncak CLI | — | — |
| Hook terminal, Desktop dan dua sesi bersamaan | — | — |
| Penanda asal, event terlambat dan dukungan Interrupt | — | — |
| Format JSONL, ID ganda dan subagent | — | — |

| Skenario | Sampel | Memori menit 60 | CPU 5 menit | Catatan |
| --- | --- | --- | --- | --- |
| B01 idle | — | — | — | — |
| B02 working | — | — | — | — |
| B03 terbuka | — | — | — | — |

| ID uji | Kondisi dan langkah | Harapan | Aktual dan bukti anonim | Status |
| --- | --- | --- | --- | --- |
| U02 | Fokus dan sudut transparan | Klik di app bawah diterima | — | Belum diuji |
| U03 | Interval present p50, p95, p99 dan jeda | Lihat kriteria visual | — | Belum diuji |
| H04 | Latensi per host, median dan maksimum | < 1 detik | — | Belum diuji |

Tambahkan baris untuk seluruh kasus yang dijalankan. Status yang tersedia adalah Belum diuji, Lulus, Gagal, Terblokir atau Tidak berlaku dengan alasan. Jangan melampirkan data mentah.

## Keputusan keluar

- [ ] Kuota terbukti terbaca tanpa mengakses kredensial.
- [ ] Event terminal dan Desktop lokal terbukti sampai.
- [ ] Pemilik menilai animasi 165 Hz mulus dan klik tembus benar.
- [ ] Memori idle di bawah 30 MB setelah satu jam, dengan CPU tercatat.
- [ ] Setiap penyimpangan punya keputusan dan bukti pengujian ulang.
- [ ] Pemilik menyetujui lanjut ke v0.1.

**Keputusan saat ini** tetap pada Fase 0.  
**Alasan, tindak lanjut, penanggung jawab dan tanggal review** —

## Bukti untuk perluasan 1.5

Riset sumber selesai. Seluruh uji host, media dan performa berikut **belum dijalankan**.

| ID | Host atau kondisi yang perlu dicatat | Versi dan hasil |
| --- | --- | --- |
| X01–X04 | Jumlah sesi, arah, interupsi, FPS dan DPI | — |
| X05–X06 | Codex CLI dan Desktop native, trust, identitas, bucket | — |
| X07–X08 | Antigravity App, CLI, IDE, Background dan satuan kuota | — |
| X09–X11 | Spotify, browser, materi lokal sintetis dan waktu cover | — |
| X12 | Overhead setiap adapter dan gabungan | — |

Pisahkan laporan per host dan build. Catat status aktivitas, perhatian dan kuota sendiri-sendiri. Lampirkan hanya bukti yang disamarkan.

## Bukti performa 1.6

O01–O06 dan X12 belum diukur. Catat hasil di [benchmark.csv](benchmark.csv) per cakupan proses sesuai [prosedur](PERFORMA.md). Simpan versi host, DPI, driver, perangkat dan mode daya untuk tiap run. Peninjauan SVG dan tes logika prototipe tidak membuktikan performa native.

## Bukti visual empty state

- Build rilis diuji lewat `--empty-preview`; screenshot native 96 DPI ditangkap dengan Orca.
- Ring empty state kini netral (`#A3A3A3`, track `#414145`, stroke 3,45 DIP), sesuai `design/frames/12-empty.svg`; judul tampil `Agents · 0` inline dan isi tetap terpusat.
- Footer Fase 0 kini memakai pill 36 DIP dengan latar `#171719` dan tab aktif inset `#2B2B2B`; Agents/Music dan aksi debug tetap tersedia.
- Screenshot rilis mengonfirmasi bentuk pill dan state aktif. Klik pointer tidak diuji: Orca menolak aksi koordinat latar yang akan mengambil alih pointer.
- `Demo offline` akurat untuk preview tanpa listener. Navigasi lengkap v0.1 belum diaktifkan pada Fase 0.

## Pemeriksaan lokal workspace

- `cargo fmt --all -- --check` dan `cargo clippy --workspace --all-targets -- -D warnings` lulus.
- `cargo test --workspace` lulus: 44 tes, 0 gagal.
- `cargo build --workspace --release --target x86_64-pc-windows-msvc` lulus.
- Gate Fase 0 tetap terbuka; hasil ini tidak membuktikan event host/Desktop, klik tembus, animasi 165 Hz, atau baseline B01 lengkap tiga run.

## Gate otomatis dan pacing adaptif

- **P0-02 / D01, sintetis:** `tools/Test-UsageReport.ps1 -SelfTest` lulus tanpa menjalankan Claude. Pembandingan meter Desktop tetap tertunda.
- **P0-03 / H03, sintetis:** lima tes pipe dan tes startup helper pasif lulus. `zenlid-hook.exe` rilis 250.368 byte. Ini tidak membuktikan latensi event atau profil Desktop.
- **P0-04 / U02 dan P0-05 / U03:** smoke test rilis `--smoke-test` keluar 0. Pada jendela rilis 96 DPI, input sintetis pada tab Music dan Agents menghasilkan 15 dan 16 tinggi region berbeda (termasuk ukuran stabil). Titik tengah mengenai notch, dua sudut bawah tembus menurut `WindowFromPoint`, posisi kiri dan atas tetap, dan notch tidak mengambil fokus. Preview ditutup. Validasi ini tidak mengukur FPS present atau menggantikan klik fisik.
- **P0-05 / U03, pacing:** tes scheduler mencakup monitor 30, 60, 75, 100, 144, 165 dan 240 Hz. Target pada 60/100/165 Hz adalah 60/50/55 fps. Simulasi pegas lintas laju dan perubahan target pada 120 ms lulus. Cincin tetap 30 fps; ketika diam tidak ada timer frame aktif. Pengukuran present dan konsumsi sumber daya belum diulang.
- Format, Clippy `zenlid-app` dan `zenlid-core`, 21 tes bertarget dan build rilis MSVC workspace lulus melalui RTK. `zenlid.exe` rilis 341.504 byte. Catatan ini mendahului pengukuran B01 yang dirangkum di bagian akhir; pengujian host nyata tetap tertunda.

### P0-03 / H01–H02 · Interupsi dan hook subagent terlambat

- Regresi deterministik: setelah `Interrupt` atau prompt baru, permintaan subagent dengan counter helper dari giliran lama tidak membuka kabar kembali. Permintaan sah dalam giliran sekarang tetap tampil meski event alat induk yang lebih baru sudah diterima.
- Dua profil sintetis unik diuji lewat executable rilis Windows x64 pada 96 DPI. Event profil lain tidak membuka kabar. Event subagent membuka satu kabar, notifikasi cadangan tidak mengubah bentuk, `Interrupt` menutup kabar, dan `idle_prompt` tidak membukanya lagi. Prompt baru menerima permintaan baru; `StopFailure` menutup kabar. Semua sembilan proses helper keluar 0 tanpa stdout/stderr. Preview ditutup.
- Format, Clippy core, 15 tes Claude, lima tes pipe, satu startup app dan build rilis app/helper lulus melalui RTK. Tidak menjalankan Claude, mengubah profil, atau mengukur B01. Ini tidak membuktikan perilaku Esc, `StopFailure` atau latensi H04 pada host nyata.

### P0-03 / H03–H04 · Latensi kabar sintetis sampai teks muncul

Windows x64 pada 96 DPI. Binary rilis dengan awalan SHA-256 `eaaff7381b605413` (app) dan `05fc8a96eb795502` (helper). Fixture `PermissionRequest` dikirim lewat stdin helper pada profil sintetis terisolasi. Semua proses helper keluar 0 tanpa output.

| Ukuran | Sampel | Minimum (ms) | Median (ms) | Maksimum (ms) |
| --- | ---: | ---: | ---: | ---: |
| Helper tanpa pipe | 12 | 16,2 | 17,8 | 24,8 |
| Helper dengan pipe aktif | 12 | 14,7 | 16,7 | 18,3 |
| Peluncuran helper sampai teks `Write permission · Review in Claude` tampak | 12 | 176,1 | 181,7 | 184,0 |

Sampel terakhir membandingkan 657 piksel teks terhadap tampilan stabil pada crop milik Zenlid. Jeda sampling median 4,6 ms, maksimum 5,2 ms. Tidak menyimpan cuplikan atau payload mentah. Preview ditutup tanpa mengambil alih pointer. Pengukuran termasuk peluncuran helper; ini bukan timestamp present atau latensi host. Bukti H03 hanya mencakup dua kondisi di tabel, bukan peluncuran dingin, kondisi pipe sibuk atau stdin macet. H04 untuk terminal/Desktop nyata dan B01 tetap tertunda.

### P0-05 / U03 · Slot frame yang terlewat

- Scheduler sebelumnya bisa menjadwalkan frame langsung setelah UI melewati tenggat. Kini slot yang terlewat dibuang dan scheduler menunggu satu interval sebelum frame berikutnya. Jitter 0,4 ms masih mengikuti jadwal semula.
- Tes jam deterministik mencakup jeda tepat satu interval, satu interval tambah 0,4 ms, dan 200 ms. Format, Clippy app, lima tes window, satu startup test, dan build rilis MSVC lulus lewat RTK.
- Build rilis 96 DPI bertransisi Agents kosong → Music → Agents dengan anchor tetap. Sudut bawah tetap tembus menurut hit test Win32 dan jendela tidak mengambil fokus. Preview ditutup. Ini bukti geometri, bukan pengukuran present atau CPU. Tidak ada run B01.

### P0-04 / W01–W03 · Pemulihan release dengan pipe aktif

- Uji singkat lewat RTK memakai preview Claude rilis 96 DPI dengan profil sintetis terisolasi. Pesan suspend/resume, `WM_DISPLAYCHANGE`, dan `TaskbarCreated` dikirim hanya ke HWND preview. Tidak mengubah daya, pengaturan monitor, atau Explorer.
- Saat tersembunyi, preview dipindah ke monitor kedua. `WM_DISPLAYCHANGE` mengembalikannya ke posisi awal di monitor utama tanpa membuatnya terlihat atau mengambil fokus.
- Saat suspend pertama, permintaan sintetis masuk lewat helper rilis dan baru terlihat sesudah resume. Saat suspend berikutnya, `SessionEnd` menghapus permintaan lama dan `Interrupt` menyelesaikan permintaan baru. Setelah resume, notch kembali kompak tanpa mengulang kabar. Lima proses helper keluar 0 tanpa output; preview ditutup.
- Ini membuktikan jalur pipe dan pemulihan pada executable rilis, bukan sleep fisik, perubahan monitor nyata, fullscreen foreground, atau B01.

### P0-04 · Footer tengah frame 12

- Pada `--empty-preview`, pill selebar 176 DIP dan tinggi 36 DIP berada di tengah. Agents dan Music menampilkan label serta ikon native beraksen saat aktif. `Exit preview` tetap terpisah; `Test demo notice` tidak muncul di footer preview kosong dan tetap tersedia di demo.
- Build rilis 96 DPI menerima klik sintetis Agents → Music → Agents. Aksen ikon mengikuti halaman, bekas area tombol debug tidak bereaksi, dan `Exit preview` menutup jendela. Screenshot native pada halaman Agents diperiksa. Format, Clippy app, startup test dan build MSVC lulus lewat RTK. Tidak ada B01 atau tab baru.
- Pusat header preview disejajarkan dengan frame 12. `Demo offline` dipindah ke footer agar header tidak memuat status debug. Music kosong menampilkan ikon, `Nothing playing`, dan penjelasan sumber media belum terhubung, tanpa kontrol palsu.
- Klik sintetis pada build rilis 96 DPI memastikan Agents dan Music kosong sama-sama 540 × 234 DIP, aksen aktif tepat, dan tombol keluar menutup jendela. Screenshot Music diperiksa. Format, Clippy app, startup test, dan build MSVC lulus lewat RTK; tidak ada integrasi media atau B01.

### P0-04 · Navigasi bersama semua preview native

Pill tengah, ikon, dan aksen tab sekarang dipakai bersama oleh Demo, Claude, dan preview kosong. Header Agents memakai jumlah sesi inline. Kontrol demo dan paging Claude berada di luar pill. Music tanpa sumber tetap ringkas; kabar yang masuk memperbesar panel tanpa memindahkan tab atau menutup pilihan.

Pada build rilis MSVC 96 DPI, input sintetis memverifikasi **Test limits**, **Test notice**, **Clear notice**, tab Agents/Music, dan tombol keluar. Dengan empat sesi Claude sintetis, **Next** berpindah halaman dan berhenti di batas, **Prev** kembali, dan klik banner membuka Agents tanpa menyelesaikan izin. Cuplikan Demo dan Claude diperiksa. Preview kosong tetap 540 × 234 DIP pada Agents dan Music. Semua preview ditutup. Format, Clippy app, startup test dan build rilis lulus melalui RTK. Tidak ada integrasi media, tab tahap lanjutan, atau B01.

### P0-04 · Kabar izin pasif frame 02

Kabar ringkas 480 × 72 DIP memakai cincin statis di kiri, judul putih, alias sesi dan alat di bawah judul, serta `Review in Claude` di kanan. Jenis permintaan pertanyaan memiliki judul tersendiri. Asal Desktop atau terminal tidak ditampilkan tanpa bukti. Demo tetap ditandai sintetis. Kabar yang muncul saat panel terbuka tetap memakai banner lama.

Build rilis 96 DPI menampilkan kabar Bash, AskUserQuestion, dan demo sintetis pada area 480 × 72 piksel. Ketiga screenshot native diperiksa; judul dan tindakan sesuai masing-masing jenis, tanpa jam atau tombol keputusan. Setup tidak menjalankan Claude dan tidak mengubah profil pengguna. Format, Clippy aplikasi, smoke test startup, dan build rilis MSVC lulus lewat RTK. Smoke test mengklik area tindakan di kanan: klik lama tidak mengikuti pergantian sumber, dan klik baru membuka Agents tanpa menyelesaikan izin.
Pada executable rilis dengan dua permintaan sintetis, klik `Review in Claude` membuka Agents dan kedua sesi tetap terlihat. Setelah `SessionEnd` pertama, banner permintaan kedua masih tampil. Setelah `SessionEnd` kedua, panel kembali ke keadaan tanpa sesi dan banner hilang. Preview ditutup.

### P0-04 · Panel Agents frame 03

Panel Demo menampilkan satu kartu depan di atas dua lapis dekoratif dan dua sesi ringkas di bawahnya. Tiap sesi tetap bisa dipilih, disematkan, dan dipakai untuk simulasi kabar. Saat kabar tertunda, daftar bergeser ke bawah banner. Banner tidak menyelesaikan permintaan; setelah antrean habis, sesi yang disematkan kembali ke depan. Panel Claude pasif tetap memakai daftar dan paginasi.

Pada rilis MSVC 96 DPI, uji native sintetis memverifikasi tiga warna lapisan, klik pada lapisan dekoratif yang tidak mengubah pilihan, pemilihan sesi ringkas, pin di bagian atas kontrol, gulir panel dan perlindungan pin, serta pemulihan pin setelah kabar ditutup. Smoke test memeriksa bahwa klik banner tidak mengubah antrean. Screenshot diperiksa dan preview ditutup. Format, Clippy aplikasi, startup test, dan build rilis lulus melalui RTK. Tidak ada uji host nyata atau B01.

### P0-06 · B01-static-08

Run B01 3.600 detik pada release Windows x64, 96 DPI, 12 prosesor logis. Listener demo terverifikasi berjalan pada PID yang sama dengan proses utama. Seri valid: 3.601 sampel, tidak ada sampel di luar kondisi tertutup, jeda sampel maksimum 1,201 detik.

Private working set pada akhir run 3.215.360 byte; median lima menit terakhir 2.936.832 byte, p95 dan puncak lima menit terakhir 5.382.144 byte, puncak seluruh run 13.996.032 byte. CPU lima menit terakhir 0,265625 detik, atau 0,00738% kapasitas mesin. SHA-256 executable `89d4bfa5b83a87dc2cba10545e5cec0c97ed647d9edba594e448236d360d0b14`.

Run ini memenuhi ambang B01 untuk sampel kedua dari tiga. B01 belum selesai; satu run valid tambahan masih diperlukan. P95 present tidak diukur.

Percobaan berikutnya berhenti setelah 3.509 detik karena aplikasi mengklasifikasikan jendela foreground sebagai `primary_fullscreen`. Klasifikasi ini tidak membuktikan aplikasi benar-benar fullscreen. Listener demo terverifikasi; 3.510 sampel tercatat, dengan satu sampel di luar kondisi tertutup. Seri tidak valid dan tidak dihitung untuk B01. Working set akhir 3.616.768 byte dan CPU lima menit terakhir 0,02995%; angka parsial ini bukan hasil baseline. P95 present tidak diukur.

Pengulangan kedua juga terhenti setelah 1.618 detik dengan klasifikasi `primary_fullscreen`; listener tetap terverifikasi dan satu sampel keluar dari kondisi tertutup. Status fullscreen aktual tidak diverifikasi. Seri tidak valid dan angka parsial tidak dihitung untuk B01.

### P0-04 · Percobaan klik tembus dengan Orca

Notch release berjalan pada posisi utama (679, 0), ukuran HWND 562 × 326. Target uji sementara diletakkan di bawahnya pada posisi yang seharusnya tembus di sudut kiri bawah notch. Orca menolak membawa target PowerShell ke foreground (`window_not_focused`); tidak ada input pointer terkirim. Klik tembus fisik tidak terbukti dan tidak dihitung lulus. Preview dan target uji ditutup; skrip sementara dihapus.

`tools/Test-NotchClickThrough.ps1` dijalankan melalui RTK. Preview terbuka tetapi tersembunyi setelah classifier melabeli foreground sebagai jendela tanpa caption yang menutupi monitor utama. Ini tidak membuktikan fullscreen aktual. Skrip membersihkan preview; harness belum mencapai klik marker, jadi klik tembus tetap belum diuji.

## A1, A2 dan classifier desktop

**28 Desember 2026.** Pemilik menyetujui dua aturan baru di `AGENTS.md`: lanjut tanpa konfirmasi, serta A1/A2 murni di core selama Fase 0 menunggu uji manual.

**Classifier.** Jendela desktop `explorer` berkelas `WorkerW` terukur tanpa caption dan membentang di semua monitor (-1080,-348 sampai 1920,1572). Classifier hanya mengecualikan `GetDesktopWindow` dan `GetShellWindow` (`Progman`), sehingga `WorkerW` di foreground terhitung fullscreen. Sekarang kelas `WorkerW` dikecualikan dan diuji dengan jendela sintetis sekelas. Dugaan, belum terbukti: ini penyebab dua interupsi B01 dan harness yang tersembunyi.

**A1.** `limits.rs`: parsing laporan `/usage` dan status line, penggabungan per jendela dengan nomor urut, usia 15 menit dan 6 jam, `checking` setelah reset, ambang 70/90, kabar pulih. **A2.** `claude.rs` kini menghasilkan kabar izin, selesai (> 30 detik) dan gagal; `notices.rs` mengurutkan antrean dan masa tayang 6 detik. Semuanya fixture sintetis. Saat catatan ini dibuat, keduanya belum dipasang ke UI dan `limits.json` belum ditulis; [integrasi v0.1](#v01-dev--integrasi-a1a7) menyelesaikannya. Ini bukan bukti D01–D03 atau H01–H04 pada host nyata.

`cargo fmt --check`, clippy `-D warnings`, seluruh tes workspace (35 core, 12 app, 5 hook, 2 startup) dan build rilis MSVC lulus melalui RTK.

## v0.1-dev · Integrasi A1–A7

**29 Desember 2026 (UTC+7), Windows 11 x64 build 22631.4169.** Build lokal MSVC pada monitor utama 1920 × 1080, 165 Hz, 96 DPI. `cargo fmt --all -- --check`, `cargo clippy --offline --workspace --all-targets -- -D warnings`, `cargo test --offline --locked --workspace` (96 lulus, 0 gagal) dan `cargo build --offline --locked --workspace --release --target x86_64-pc-windows-msvc` lulus melalui RTK. Ukuran `zenlid.exe` 1.024.000 byte, `zenlid-hook.exe` 455.680 byte dan `zenlid-settings.exe` 528.384 byte. Ukuran helper memenuhi batas H03; bukan pengukuran latensi.

**A1–A4.** Profil `CLAUDE_CONFIG_DIR`, data aplikasi dan CLI sintetis terisolasi. Connect dua kali, event lewat helper rilis, Disconnect. Panel menampilkan 62% untuk lima jam, 41% mingguan dan 36,5 ribu token sesi dari JSONL sintetis. Uji 79% dan 91% menampilkan warna ambang yang berbeda. Kabar izin mendahului kabar ambang. Setelah resolusi, sesi kembali bekerja. Setelah Disconnect, panel meminta sambungan lagi. Ini tidak membuktikan kompatibilitas CLI atau Desktop nyata.

**A5–A6.** Jendela native dengan input sintetis: tertutup 440 × 32, izin 480 × 72, detail 540 × 304, dua sesi 540 × 420 dan tanpa sambungan 540 × 234 piksel. Perpindahan Music (540 × 280) dan Agents berhasil. Menonaktifkan Music mengembalikan panel ke Agents. Tujuh halaman Settings dibuka. Save pada Display mengubah skala aplikasi ke 125% tanpa restart (550 × 40 setelah transisi). DPI Windows tidak berubah. Pengujian ini tidak mengubah startup, mengendalikan pemutar, atau mengukur latensi media.

**A7.** `tools/Measure-NotchIdle.ps1 -Scenario B01`, `B02` dan `B03` dengan `-Seconds 5` dan direktori keluaran terpisah: masing-masing enam sampel, `runResult=diagnostic`. SHA-256 `zenlid.exe`: `93094219920f606a94a1d56c7bf7f86574225795fdefbdefadbfc032ce097299`. Ketiganya memakai beban sintetis. Tidak ada kesimpulan CPU lima menit, RAM satu jam atau stabilitas 14 hari dari hasil ini.

**A6 · Ikon tray, 29 Desember 2026.** Mode live menambahkan ikon ke area notifikasi Windows. Klik kiri membuka Settings, klik kanan membuka menu yang sama dengan notch. Pada build rilis `zenlid.exe` 1.027.072 byte, pesan klik sintetis membuka Settings dan menu. Klik kedua tidak menambah proses Settings. Ikon tetap ada setelah `TaskbarCreated` dan hilang setelah keluar dengan kode 0. Hash dan diagnostik A7 di atas berasal dari build sebelum ikon ini. Klik fisik, fokus Settings setelah klik fisik, dan tampilan ikon di taskbar belum diuji.

**A1, A4 · Profil asli, 29 Desember 2026.** Atas permintaan pemilik, `zenlid-hook.exe connect` dijalankan pada profil default dengan Claude Code 2.1.358 (npm). Sebelas handler ditambahkan. Grup hook lama dan kunci lain di `settings.json` tidak berubah, dan backup identik dengan berkas semula. Event nyata diterima dengan host tidak dikenal. Limit lima jam, mingguan dan mingguan per model terbaca dari `/usage`.

Pembacaan pertama gagal karena dua sebab. Folder probe berisi subfolder kosong sisa `tools/Test-UsageReport.ps1`; subfolder itu dihapus. Selain itu, aplikasi selalu mengisi `CLAUDE_CONFIG_DIR` untuk CLI. Saat variabel itu diisi dengan profil default, `claude auth status` mengembalikan `email` dan `orgId` null, sehingga login ditolak. Aplikasi kini mewariskan variabel tersebut apa adanya. Angka belum dibandingkan dengan Claude Desktop.

**A3 · Token dan biaya, 29 Desember 2026.** Skrip terpisah menghitung ulang 2.450 pesan dari 11 log JSONL di profil asli, tanpa memakai kode Zenlid. Token dan estimasi biaya untuk sesi aktif, hari ini dan jendela lima jam sama dengan angka di panel. Tabel harga yang dipakai sama, jadi ini membuktikan penjumlahan, bukan kebenaran harga. Log diproses di memori; isi pesan tidak ditampilkan atau disimpan.

**A4 · Penemuan CLI.** Instalasi npm hanya menaruh shim di `PATH`, sehingga `claude.exe` sebelumnya harus dipilih manual. Pencarian kini juga memeriksa `node_modules\@anthropic-ai\claude-code\bin\claude.exe` di tiap folder `PATH`. Tanpa `cli_path`, `zenlid-hook.exe version` menemukan 2.1.358.

**H03–H04 · Latensi, build rilis, profil terisolasi.** Waktu diukur dari luar proses, termasuk pembuatan proses helper.

| Pengukuran | Sampel | Median | P95 | Maksimum |
| --- | ---: | ---: | ---: | ---: |
| Helper, aplikasi tidak berjalan | 60 | 17,6 ms | 22,4 ms | 24,1 ms |
| Helper, aplikasi berjalan | 60 | 18,0 ms | 21,6 ms | 23,2 ms |
| Permintaan izin sampai bentuk notch mulai berubah | 20 | 47,5 ms | 54,3 ms | 56,0 ms |

Helper memenuhi target 50 ms dan ukurannya 456.192 byte. Baris terakhir mengamati region jendela dengan event sintetis, bukan present frame pertama atau keterlambatan host.

**Beban pada akun asli.** Selama 60 detik pada menit ke-8 dengan satu sesi bekerja: CPU 0,24% kapasitas mesin, private working set sekitar 19,3 MB dan 616 handle tetap. Proses memiliki 57 thread; 55 dibuat dalam 10 detik pertama dan jumlahnya tidak bertambah. Ini sampel singkat, bukan run B02.

**M01 · Pemutar nyata.** Halaman Music menampilkan cover, judul, artis, timeline, volume dan kontrol dari Rustify, lalu berganti ke lagu berikutnya. Waktu pergantian tidak diukur dan tidak ada kontrol yang ditekan.

**Konfirmasi pemilik, 29 Desember 2026.** Setelah diminta memeriksa klik fisik ikon tray, tombol Music dan kecocokan limit dengan Claude Desktop, pemilik melaporkan semuanya aman. Laporan tidak memuat angka, versi atau rincian per langkah, dan memakai profil asli.

**A5 · Tampilan dan gerak notch, 29 Desember 2026.** Mode live kini mengikuti frame 02–05. Navigasi memakai pill ikon, Music memakai ikon transport dan sampul bersudut bulat, dan Agents memakai kartu sesi serta batang limit. Tinggi panel mengikuti isi sampai 420 DIP. Kabar mendorong isi halaman turun dan tidak lagi menutupinya. Gerak baru: isi memudar masuk 180 ms, batang limit mengisi 500 ms, sorot kontrol 120 ms, dan lagu atau sampul baru memudar masuk. Semuanya berhenti sendiri dan tidak berjalan saat animasi Windows mati. Indikator suara memakai skala desibel, sebab pemutar bervolume rendah sebelumnya tampak diam.

Diperiksa pada build rilis lewat cuplikan: akun asli dengan Rustify, enam sesi sintetis, kabar izin di dalam dan di luar panel, serta skala aplikasi 100% dan 150%. Klik sintetis pada tab, halaman daftar, pilih sesi dan pin mengenai sasaran. CPU 0,22% selama 10 detik dengan panel terbuka, enam sesi dan musik berjalan. Belum diperiksa: sorot dengan pointer nyata, geser garis waktu, kontras tinggi, animasi Windows mati dan interval present.

**A6 · Tampilan Settings, 29 Desember 2026.** Jendela Settings mengikuti frame 11: satu kartu per setelan, sakelar geser, ikon di sidebar dan kolom isian bersudut bulat. Kontrolnya tetap checkbox, radio dan edit bawaan Windows; hanya gambarnya yang diganti lewat GDI+. Pilihan meter berubah dari daftar menjadi tiga segmen. Data ikon dipakai bersama notch dari `zenlid-core`.

Diperiksa pada build rilis di desktop Windows terpisah dengan profil terisolasi, 96 DPI. Tujuh halaman dibuka. Sakelar bergeser sekitar 120 ms, spasi mengubah sakelar, panah kanan memindahkan segmen, dan Tab berpindah kontrol. Angka di luar batas ditolak tanpa menulis berkas; nilai sah tersimpan. Objek GDI tetap 25 setelah 180 pergantian halaman. Belum diperiksa: DPI lain, kontras tinggi, pembaca layar dan animasi Windows mati.

**A5 · Kesamaan dengan desain, 29 Desember 2026.** Tata letak live kini memakai koordinat, warna dan bobot font dari frame 01–05 dan 12. Teks memakai sumbu bobot Segoe UI Variable, bukan bobot terdekat. Agents terbagi menjadi daftar dan detail; satu sesi langsung membuka detail. Batang limit dan panah tepi yang tidak ada di desain dihapus; panah hanya muncul saat pointer mendekat. Tab versi lanjutan dan ikon lirik tetap tidak ditampilkan karena fiturnya belum ada. Rincian token, jam reset dan limit per model tampil saat kolom disorot.

Cincin dan equalizer digerakkan DirectComposition. Selama transisi, keduanya dilukis di dalam frame dengan fase yang sama. Pergantian kartu memindahkan posisi dan warna setiap lapisan secara menerus. Tangkapan layar berturut-turut pada monitor 165 Hz menunjukkan perubahan pada hampir tiap sampel, dengan jarak sampel sekitar 6 ms. Ini bukan pengukuran present. CPU 0,16% selama 8 detik dengan tiga sesi yang berotasi dan musik berjalan. Kontras tinggi, skala selain 100% dan animasi Windows mati belum diperiksa pada tampilan ini.

**A5 · Kontrol Music sesuai kemampuan sumber.** Nama artis dan sumber menjadi area klik kedua untuk berpindah sumber. Shuffle dan Repeat tetap pada posisinya saat tidak didukung, tetapi redup dan tidak bisa diklik. Timeline hanya tampil jika sumber mendukung seek dan durasi valid. Pada build rilis dengan profil terisolasi, klik sintetis pada nama memindahkan panel 540 × 280 ke pemutar PCM senyap. Dengan pemutar fixture yang melaporkan durasi tanpa mendukung seek, timeline tidak tampil. Formasi dan posisi tombol tetap. Format, Clippy `zenlid-app`, sembilan tes dashboard, dan build rilis MSVC lulus melalui RTK. Kontrol pemutar pengguna tidak ditekan; hasil ini bukan bukti latensi atau kompatibilitas M01–M02.

**A5 · Sumber Music (K25).** Pada build rilis dengan profil terisolasi, Windows mendaftarkan sesi transport dari fixture PCM senyap di PowerShell. Dengan sumber lain diabaikan, panel tetap menampilkan `Nothing playing`; tanpa daftar pengabaian fixture, Rustify tetap tampil tanpa tombol pindah sumber tambahan. Tes sintetis juga memastikan VoiceMeeter, terminal, dan game yang lebih keras tidak mengalahkan Spotify atau browser. Format, Clippy `zenlid-app`, delapan tes media dan build rilis MSVC lulus. Apple Music dan Spotify tidak dijalankan pada cek native ini.

**A6 · Settings berkelompok.** Tata letak referensi diadaptasi dengan ikon Zenlid, sidebar ringkas, About di bawah, dan kartu berisi beberapa baris dengan pembatas. Hanya tujuh halaman v0.1 yang tampil. Diagram Display menerangkan posisi pada monitor utama tanpa menambah pemilih monitor. Pada build rilis di desktop terpisah, profil terisolasi, 96 DPI, area klien berukuran 652 × 552 DIP dan semua halaman ditinjau lewat cuplikan. Spasi mengubah sakelar, panah kanan memilih Weekly, ukuran 99% ditolak tanpa menulis konfigurasi, dan Save serta Reload mempertahankan nilai sah. Format, Clippy `zenlid-settings`, dua tes Settings, dan build rilis MSVC lulus. Kontras tinggi dan DPI lain tidak diuji pada tampilan ini.

**A6 · Ikon Claude Code.** Sidebar mengambil ikon resmi yang tertanam dalam `claude.exe` lokal tanpa menjalankan CLI. Cuplikan General pada 96 DPI memperlihatkan ikon oranye resmi. Dengan lokasi CLI sintetis yang tidak ada, sidebar memakai ikon vektor Zenlid. Kedua profil terisolasi melewati cek tujuh halaman, navigasi keyboard, validasi, Save dan Reload. Format, Clippy `zenlid-settings`, dua tes Settings dan build rilis lulus lagi setelah perubahan ikon.

**A5–A6 · Notch ringkas dan reveal fullscreen (K26).** Build rilis MSVC pada 96 DPI dengan profil terisolasi: notch idle 176 × 26 piksel, notch sesi aktif 353 × 26, dan panel kosong 433 × 188. Jendela borderless topmost sementara memicu hide melalui notifikasi Windows tanpa injeksi pesan refresh. Pointer sintetis di sisi atas tidak membuka notch. Hover tengah membuka panel setelah dwell, panel berada di atas fixture tanpa mengambil fokus, tetap terbuka saat pointer di dalam, lalu sembunyi lagi saat ditinggalkan. Memperkecil fixture mengembalikan notch. Tes waktu monoton memeriksa batas 200/400 ms; waktu visual aktual tidak diukur. Format, Clippy app/core/Settings, tes bentuk dan gerak, dashboard, visibilitas, startup native, Settings dan build rilis lulus. B01–B03 masing-masing enam sampel dalam lima detik (`diagnostic`), bukan baseline. Game fullscreen eksklusif belum diuji.

**A6 · Sembunyi saat idle (K27).** Build rilis MSVC, profil terisolasi, 96 DPI, Music dimatikan. Dengan pilihan 1 menit, notch 176 × 26 piksel sembunyi sekitar 59,7 detik setelah kursor dipindah. Hover di sisi tepi atas tidak membukanya; hover tengah membuka panel tanpa mengubah fokus dan panel sembunyi lagi setelah ditinggalkan. Event sintetis untuk sesi baru dan permintaan izin memunculkan notch, dan notch bertahan selama sesi bekerja atau permintaan menunggu. Peluncuran kedua membuka panel. Saat idle dan tertutup aplikasi fullscreen, sesi baru tidak memunculkan notch sampai fullscreen selesai. Memilih Off memunculkannya lagi tanpa restart. Setelah kasus pertama, akhir hitungan dipicu dengan pesan timer sintetis. Selama tersembunyi, proses memakai 15,6 ms CPU dalam 10 detik; ini cek singkat, bukan baseline. Di Settings, nilai awal 5 menit, panah kanan memilih 10 menit, dan Save menulisnya. Format, Clippy workspace, tes konfigurasi core, tes app, hook, Settings dan build rilis lulus. Bangun karena musik hanya diuji lewat tes unit.

**B2 sebagian · Hitung mundur (K28).** Build rilis MSVC, profil terisolasi, 96 DPI. Halaman Timer 433 × 210 piksel ditinjau saat siap, berjalan, dijeda dan dengan kabar di atasnya. Hitungan 1 menit selesai 59,76 detik setelah klik Start menurut skrip uji. Aplikasi yang dibuka ulang melanjutkan sisa waktu dari `timer.json`; timer yang habis saat aplikasi tertutup langsung menampilkan kabar. Di belakang jendela fullscreen, timer selesai tanpa memunculkan notch dan kabarnya tampil setelah fullscreen selesai. Notch tidak sembunyi karena idle selama timer berjalan. Dengan pemutar aktif, sisa waktu tampil sebagai garis di tepi bawah. Roda di atas ring mengubah menit. Mematikan Show Timer menghentikan timer. Waktu CPU selama 10 detik hitungan berjalan pada notch tertutup di bawah resolusi pengukuran 15,6 ms; bukan baseline. Format, Clippy workspace, 60 tes core, 43 tes app, 13 tes hook, 2 tes Settings dan build rilis lulus. PC tidak ditidurkan, jadi F01 belum terpenuhi.

Pemilik melaporkan bunyi awal hanya memakai bunyi bawaan Windows. Timer kini memakai nada buatan sendiri yang dihitung saat dijalankan: tiga nada naik, dua kali, sekitar 2,8 detik. Pada build rilis, meter sesi audio proses Zenlid membaca puncak 0,5 dan dua rangkaian nada saat timer habis. Dengan Notification sounds dimatikan, sesi itu tetap senyap. Kabar lain masih memakai bunyi Windows. Gate yang sama lulus lagi dengan 61 tes core.

**B3 · Rak file (K29).** Build rilis MSVC, profil terisolasi, 96 DPI, dengan kursor sintetis dan operasi OLE asli. Menyeret file dari jendela uji dan dari File Explorer ke notch membuka panel 433 × 210 di halaman Shelf. Sumber yang menawarkan Copy, Move dan Link hanya menerima Copy, dan file asal tetap ada. Menyeret item ke folder Explorer menyalinnya. Dengan Shift, file berpindah dan item hilang dari rak. Lepas di notch sendiri ditolak, dan Esc membatalkan tanpa mengubah isi. File yang diganti namanya tampil `Missing`. Klik dua kali, Show in folder, Copy, Copy path, Remove, tombol hapus, gulir sepuluh item, batas jumlah, Remove after dragging out, mematikan Shelf dan isi setelah aplikasi dibuka ulang berjalan sesuai harapan. Clear all mengosongkan rak tanpa menghapus file asli. Saat notch tersembunyi karena idle, menahan file di tepi atas membukanya dan notch sembunyi lagi setelahnya. Settings menolak batas 31 dan menyimpan 12.

Pemuatan pratinjau pertama dapat memakan lebih dari satu detik karena Windows memuat komponen Explorer, jadi status file dikirim lebih dulu. Komponen itu tinggal di proses: pada satu sesi, working set privat 15,5 MB saat baru dibuka dan 29,9 MB setelah rak dipakai lalu dikosongkan. Ini cek singkat, bukan baseline. F02 belum selesai: browser, Discord, VS Code, file jaringan dan aplikasi yang berjalan sebagai administrator belum diuji.

**B4 · System (K30).** Build rilis MSVC, profil terisolasi, 96 DPI, Ryzen 12 thread, satu GPU NVIDIA dan empat drive tetap. Dengan 6 proses beban, `% Processor Time` membaca 68,8% sementara `% Processor Utility` 82,9%, jadi CPU memakai utility. Tiga cuplikan berurutan menunjukkan CPU 73, 74 dan 75%, sementara `Get-Counter` membaca 73,8, 74,1 dan 74,3%. GPU 6, 11 dan 13%, sementara jumlah mesin 3D pada detik yang berdekatan 5,2 sampai 13,8%. Tulisan disk tetap 20 MB/s terbaca `W 20 MB/s`, sementara penghitung Windows membaca 19,5 sampai 20,3. Memori 64% berbanding 63,9% dari WMI, dan ruang keempat drive cocok setelah pembulatan. Pembandingnya penghitung Windows, bukan jendela Task Manager. Klik pada kartu Disk berpindah drive. CPU 100% tampil merah.

Thread pengukur hanya ada saat halaman terlihat: hilang ketika panel ditutup, notch tersembunyi karena idle, dan Show System dimatikan, lalu muncul lagi saat halaman dibuka. Selama terbuka proses memakai sekitar 47 ms CPU dalam 10 detik; setelah ditutup 0 ms dalam 8 detik. Working set privat 17,9 MB sebelum dan 23,8 MB sesudah satu sesi. Ini cek singkat, bukan baseline. Pembukaan pertama menunggu Windows memuat penghitung, sedangkan berikutnya menampilkan angka sekitar 0,15 detik setelah panel terbuka. Peralihan dua GPU dan GPU tanpa penghitung hanya diuji lewat tes unit.

**B2 · Pomodoro (K31).** Build rilis MSVC, profil terisolasi, 96 DPI. Fase dipercepat dengan menulis waktu selesai beberapa detik ke depan di `timer.json`, jadi 25 menit penuh tidak ditunggu. Fokus kedua yang selesai menampilkan `Focus done · take 5`, menambah hitungan hari ini dari 25 menit dan 1 sesi menjadi 50 menit dan 2 sesi, lalu Start break memulai istirahat. Sesi keempat menawarkan istirahat 15 menit, dan sesudahnya putaran kembali ke sesi 1. Dengan mulai otomatis, istirahat langsung berjalan. Fase yang berakhir satu jam sebelumnya saat aplikasi mati dihitung selesai tetapi fase berikutnya tidak mulai. Sesi 6 dari 8 dan fokus yang sedang berjalan tetap utuh setelah aplikasi dibuka ulang. Reset mengulang fase, New round mengulang putaran. Berkas `timer.json` lama terbuka sebagai Countdown. Settings menolak fokus 4 menit dan menyimpan 50 menit, 8 sesi serta mulai otomatis. Format, Clippy workspace, 75 tes core, 48+1 tes app, 13 tes hook, 2 tes Settings dan build rilis lulus. Tes core menjalankan putaran empat sesi penuh, jeda, pergantian hari dan fase yang lewat saat tidur. PC tidak ditidurkan, jadi F01 belum terpenuhi.

**B5 · Cuaca (K33).** Build rilis MSVC, profil terisolasi, 96 DPI, permintaan asli ke Open-Meteo untuk Bandung dan New York sebagai kota contoh. Halaman menampilkan suhu, kondisi, tertinggi dan terendah serta enam jam menurut waktu setempat kota itu. Notch tertutup menampilkan ikon dan suhu menggantikan `Idle`. Semua ikon, suhu negatif, Fahrenheit dan malam ditinjau dengan data sintetis. Jaringan proses uji diblokir dengan batas laju job Windows: data lima jam lalu tetap tampil dengan `Offline · Updated 5h ago` dan hilang dari notch tertutup; tanpa data tampil `Weather unavailable`. Saat cuaca dimatikan, thread dan `weather.json` hilang dan tidak ada koneksi TCP selama sekitar delapan detik pengamatan. Mengganti kota langsung mengambil data baru. CPU saat diam 0 ms dalam 15 detik dan working set privat 16,6 sampai 17,1 MB; ini cek singkat, bukan baseline.

Di Settings, pencarian asli `Bandung` memberi tiga hasil berbeda, memilih satu mengisi koordinat, nama yang tidak ada dan jaringan mati memberi pesan yang jelas, dan lintang 95 atau kota yang belum dipilih ditolak. Uji ini menemukan Settings berhenti saat hasil dipilih, karena label tombol kosong diteruskan ke `DrawTextW` dengan alamat tidak valid. Perbaikannya ada di fungsi label bersama. Format, Clippy workspace, 80 tes core, 49+1 tes app, 13 tes hook, 2 tes Settings dan build rilis lulus. Lokasi otomatis dari Windows belum dijalankan karena memerlukan izin pemilik, jadi bagian F04 tentang izin yang ditolak belum terpenuhi. Pemulihan setelah PC tidur dan penyegaran 30 menit juga belum ditunggu.

**B7 · Urutan dan sakelar tab (K34).** Build rilis MSVC, profil terisolasi, 96 DPI. Tombol Up dan Down memindah tab, fokus mengikuti tab itu sampai ujung daftar, dan urutan tersimpan tanpa menggeser `tasks` keluar dari daftar. Sakelar di halaman Tabs dan di halaman fitur saling mengikuti. Tab yang disembunyikan manual tampil mati, tidak berubah saat disimpan, dan muncul lagi setelah dinyalakan. Menyalakan Weather tanpa kota lalu Save membuka halaman Weather dengan pesan yang jelas. Notch menampilkan urutan `timer, agents, music, system, weather, shelf` sesuai konfigurasi. Dengan semua fitur mati, thread media, limit, transkrip, pipe dan cuaca berhenti dan hanya `zenlid-services` yang tersisa dari thread bernama milik Zenlid; proses memakai 15,6 ms CPU dalam 8 detik. Ini cek singkat, bukan baseline. Format, Clippy workspace, 81 tes core, 49+1 tes app, 13 tes hook, 2 tes Settings dan build rilis lulus.

Pemilik melaporkan cuaca belum muncul. Konfigurasinya menunjukkan Use Windows location menyala tetapi Show Weather mati. Memilih kota atau lokasi Windows kini sekaligus menyalakan Show Weather. Uji Settings pada build rilis memeriksa keduanya; Clippy dan tes Settings lulus.

**B1 · Lirik (K35).** Build rilis MSVC, profil terisolasi, 96 DPI, pemutar buatan sendiri dengan file senyap dan permintaan asli ke LRCLIB. Teks lagu tidak dicatat di sini. Empat pergantian baris meleset 0–20 ms dari waktu di LRC terhadap posisi pemutar. Klik baris sebelumnya memindah lagu ke baris itu. Judul bergaya video dengan `(Official Video)` dan nama kanal VEVO menemukan lagu yang sama. Lagu tanpa lirik, instrumental, lirik tanpa waktu beserta gulirnya, dan notch tertutup dengan baris panjang tampil sesuai rancangan. Dengan alamat server yang sengaja salah, halaman menampilkan `Lyrics unavailable. Zenlid will try again.` Mematikan lirik menghentikan thread `zenlid-lyrics` tanpa memulai ulang musik. CPU 94 ms dalam 5 detik dengan panel terbuka; ini cek singkat. Sakelar tersimpan lewat Settings. Belum diuji: `Retry-After` dari server, Spotify, browser, 10 lagu untuk M03, dan DPI lain.

**M01/M02 · Lagu dan pause terlambat.** Pemilik melaporkan judul dan tombol pause terlambat berubah. Dengan Rustify, objek sesi media Windows yang sudah lama dipegang tertinggal sekitar 10 detik untuk status, begitu juga kabar perubahan judulnya. Sesi dari `RequestAsync` baru sudah benar dalam 20–50 ms, dan `TryGetMediaPropertiesAsync` memberi judul baru dalam 148 ms. Zenlid kini membaca sesi baru setelah setiap kabar atau perintah, dan sekali per detik selama ada pemutar (5 detik jika tidak ada). Setelah klik Next, judul di notch berubah dalam 296 ms, sebelumnya 10.153 ms. Setelah pause dari notch, ikon play sudah tampil pada tangkapan 1,5 detik kemudian; perubahan gambar pertama terjadi pada 18 ms. Pause dan play dari luar notch terlihat setelah 601 dan 791 ms. Durasi dan posisi lagu tetap menunggu pemutar. Nama aplikasi tidak lagi memakai akhiran `.exe`. Satu pengukuran per kasus, bukan statistik; Spotify dan browser belum diukur.

**X2/X3 · Codex, Antigravity dan omp (K37).** Build rilis, semua folder profil terisolasi. Codex CLI 0.180.0 dan omp 19.8.15 dijalankan sungguhan terhadap server model palsu di PC sendiri, tanpa akun: notch berubah ke Working saat prompt masuk dan kembali diam setelah sesi berakhir. Uji Codex memakai `--dangerously-bypass-hook-trust`; alur kepercayaan lewat `/hooks` belum diuji. Hook Antigravity dijalankan lewat `cmd.exe` dengan payload sesuai dokumentasinya, belum lewat aplikasinya: PreInvocation, pertanyaan dan kelanjutannya tampil benar, dan helper menjawab `{}`. Lima sesi dari empat agen tampil bersama dengan tanda dan warna masing-masing. Connect dan Disconnect diuji di Settings, dan hook agen lain tidak berubah pada tes. Belum diuji: permintaan izin nyata, subagent, Codex Desktop, serta Antigravity App dan IDE.

**B1 · Karaoke.** Sebagian lagu di LRCLIB punya waktu tiap kata. Pada satu baris berisi lima kata, bagian terang mengikuti waktu kata, termasuk kata terakhir yang ditarik panjang. Lagu tanpa data itu memakai laju rata. CPU proses 188 ms dalam 6 detik saat lirik tampil di notch tertutup dan 234 ms dengan panel terbuka; ini cek singkat.

**Tata letak Music.** Lirik, volume dan ganti sumber berada di kanan judul, sehingga lima tombol pemutar selalu simetris walau pemutar tidak memberi volume. Garis waktu berpusat di tombol putar dan semua tepi sejajar pada 20 DIP. Lagu tanpa lirik memakai panel 314 DIP. Ditinjau pada ukuran notch 125% dengan satu dan dua sumber; ikon volume terlihat benar dengan pemutar browser.

**B1 · Sakelar lirik di notch.** Build rilis, profil terisolasi, 96 DPI, kursor asli di tombol. Satu klik membuka tiga baris, menyimpan `online_lyrics` dan memulai thread lirik; klik berikutnya membalik semuanya tanpa menutup panel. Lima klik cepat berakhir pada keadaan yang benar. Pada konfigurasi versi lebih baru, berkas tidak berubah. Settings yang sedang terbuka menolak menyimpan sampai Reload ditekan; perilaku lama ini tidak diuji ulang.

**B1 · Koreksi sinkronisasi per lagu.** Koreksi bergerak 100 ms dalam rentang ±5 detik, diterapkan ke sorotan lirik, animasi kata dan seek, lalu dipulihkan saat lagu berganti. Config menyimpan fingerprint non-kriptografis dan nilai koreksi, bukan nama lagu atau teks lirik. Tes sintetis memeriksa batas, perpindahan lagu, pemulihan nilai, fingerprint dan round-trip config. Lulus: `rtk cargo fmt --all -- --check`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (164 tes), dan `rtk cargo build --workspace --release --target x86_64-pc-windows-msvc`. Pemeriksaan visual notch belum diulang; M03 dengan 10 lagu nyata tetap menunggu pemilik.

**B1 · Tampilan fokus tujuh baris.** Tes sintetis memeriksa tombol toggle, tinggi panel 366→470 DIP, pemetaan baris pertama/tengah/terakhir ke seek, dan kembali ke tiga baris saat lagu berganti. Lulus: `rtk cargo fmt --all -- --check`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (165 tes), dan `rtk cargo build --workspace --release --target x86_64-pc-windows-msvc`. Visual smoke belum dilakukan; M03 tetap menunggu uji pemilik atas 10 lagu.

**K38 · Bentuk, gerak dan halaman baru.** Build rilis, profil terisolasi, skala 80%, 96 DPI, 29 Desember 2026. Notch diam, minimal, dipakai dan gaya pill ditinjau di atas latar terang; bahu melengkung dan tepinya halus. Rekaman 60 fps saat hover menunjukkan notch membesar lebih dulu, lalu panel terbuka dan kepala, isi serta titik navigasi muncul berurutan. Titik berubah menjadi ikon saat kursor mendekat. CPU proses 0 ms dalam 4 detik saat diam, saat cincin berputar dan pada panel Agents, Music dan Focus; tertutup dengan timer 31 ms. Resolusi pencatatnya sekitar 16 ms, jadi ini cek singkat dan bukan pengganti B01–B03. Kecepatan bingkai pada 165 Hz belum diukur.

**A5 · Pindah halaman Settings.** Video pemilik memperlihatkan kontrol hilang satu per satu selama sekitar tujuh bingkai pada 30 fps. Pada rekaman 60 fps setelah perbaikan, tujuh perpindahan halaman masing-masing hanya punya satu bingkai perubahan. Harness Settings lama lulus tanpa perubahan.

**X2/X3 · Limit agen lain (K39).** Codex CLI 0.180.0, `agy` 1.6.4 dan omp 19.8.15 dijalankan sungguhan lewat build rilis; persen Codex, Gemini, dan akun Claude di omp tampil di halaman Agents. `agy usage --json` melaporkan nol token dan nol giliran. Hanya persen dan waktu reset yang dipertahankan. Codex dan omp juga diuji dengan CLI tiruan untuk 100%, warna merah dan pemilihan akun. omp asli dengan server model palsu menampilkan limit milik penyedia yang sedang dipakai, bukan penyedia lain. Menutup Zenlid saat pemeriksaan berjalan selesai dalam 0,04 detik tanpa proses tersisa. Belum diuji: jendela lima jam Antigravity, akun tanpa login dan Codex Desktop.

**B2 · Focus, Stopwatch dan Timer.** Pilihan 45 menit tersimpan ke pengaturan. Stopwatch tetap menghitung setelah Zenlid ditutup dan dibuka lagi. PC tidur belum diuji.

**B5 · Cuaca.** Jawaban nyata Open-Meteo untuk Jakarta tampil di Today, Tomorrow dan 7 days. Prakiraan tersimpan dari versi lama diabaikan dan diminta ulang.

**B2 · Resume setelah sleep.** Jika fase Focus lewat saat sistem ditangguhkan, resume langsung mengevaluasi deadline tanpa memulai jeda otomatis, termasuk bila keterlambatan hanya 300 ms. Timer menunda penyelesaian selama suspend agar wake timer lama tidak memproses fase sebelum resume; auto-next normal tetap diuji terpisah. Lulus: `rtk cargo fmt --all -- --check`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (167 tes), dan `rtk cargo build --workspace --release --target x86_64-pc-windows-msvc`. PC tidak ditidurkan sungguhan; F01 tetap menunggu uji pemilik.

**B3 · Drop OLE.** Hasil `IDropTarget::Drop` sekarang baru melaporkan Copy/Link setelah mendapatkan setidaknya satu path; hasil kosong atau `GetData` gagal menolak drop agar sumber tidak menerima tanda sukses palsu. Tes sintetis menutup kondisi kosong. Lulus: `rtk cargo fmt --all -- --check`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (168 tes), dan build rilis MSVC. F02 lintas aplikasi belum selesai: browser, Discord, dan VS Code menunggu uji manual.

**B4 · Batas F03.** Bukti B4 yang ada membandingkan pembacaan dengan `Get-Counter`, bukan Task Manager. Perbandingan selisih ≤5 poin pada beban stabil, dua GPU fisik, dan perangkat tanpa penghitung GPU belum dilakukan. Tes sintetis sudah mencakup pemilihan GPU tersibuk serta pembacaan GPU yang hilang; itu tidak menggantikan uji perangkat. Tidak ada perubahan kode karena belum ditemukan celah implementasi terpisah dari acceptance hardware.

**Bug · Hover setelah idle.** Penyebabnya `apply_visibility(false)` selalu mengganti `NotchMotion` dengan bentuk target, padahal pembukaan dari top-edge sudah melakukan `retarget` dan memulai animasi. Reset kini hanya dilakukan saat notch disembunyikan; saat muncul lagi, transisi yang sudah diarahkan tetap berjalan. Tes regresi unit dan seluruh gate Rust lulus: 169 tes workspace, Clippy, fmt check, serta build rilis MSVC. Gerak visual pada sesi desktop belum ditinjau ulang.

**B6 · Batas keputusan izin.** H05–H06 di `docs/PENGUJIAN.md` secara eksplisit berada di v0.5 dan menguji keputusan langsung di host. PRD hanya merancang keputusan langsung untuk Claude v0.5; fitur sekarang tetap berupa pratinjau pasif. Klaim roadmap lama bahwa H05–H06 lulus untuk setiap host tidak didukung, jadi statusnya dikoreksi menjadi tergate v0.5.

**Animasi tutup notch.** Pegas mengecil diubah dari response/damping 0,32/0,92 menjadi 0,42/0,88. Simulasi persamaan untuk panel maksimum 420 DIP memperkirakan waktu settle 584 ms menjadi 752 ms. Tes regresi memastikan gerak masih berlangsung pada 600 ms dan selesai dalam 800 ms. Lulus: fmt check, Clippy workspace, 170 tes workspace dan build rilis MSVC. Gerak visual desktop belum ditinjau ulang.

**Transisi akhir sumber, Settings dan clock.** Akhir musik dari Compact ke CompactIdle tetap memakai pegas; tes unit menunjukkan lebar antara 244 dan 500 DIP setelah 200 ms, lalu settle pada 244 DIP dalam 800 ms. Peek idle kini menyusut sebelum disembunyikan; fullscreen dan preferensi reduced-motion tetap langsung. Settings memakai entrance center 220 ms dan slide halaman 18 DIP/180 ms; clock idle berada di tengah dan lebih tebal, clock header hover digeser ke pusat. Lulus: `rtk cargo fmt --all -- --check`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (173 tes), dan build rilis MSVC. Animasi native belum ditinjau langsung di desktop.

**A2/H03 · Tes pipe sintetis.** `rtk cargo test -p zenlid-hook pipe::tests` lulus 6 tes dan `rtk cargo test -p zenlid-hook --test startup` lulus 2. Ini melengkapi bukti otomatis helper/pipe; tidak membuktikan host Desktop/terminal atau latensi H04.

**A2/H01–H02 · Sesi dan antrean sintetis.** `rtk cargo test -p zenlid-core claude::tests` lulus 17 tes; `rtk cargo test -p zenlid-core notices::tests` lulus 2 tes. Cakupan mencakup prioritas permintaan, deduplikasi, usia kerja, sesi anak, pembaruan terlambat, dan masa tayang kabar. Hasil ini tidak mengukur event host nyata atau latensi hingga frame tampil.

**A1/D01–D03 · Limit sintetis.** `rtk cargo test -p zenlid-core limits::tests` lulus 12 tes untuk laporan penuh/sebagian/null/kosong/rusak/jenis baru, respons usang dan umur 15 menit/6 jam, ambang 70/90 dan pemulihan setelah reset. Ini membuktikan reducer/parser sintetis, bukan kecocokan kuota host nyata.

**A3/D04–D05 · Agregasi sintetis.** `rtk cargo test -p zenlid-core tokens::tests` lulus 4 tes: salinan valid terakhir per ID, baris rusak/duplikat dan kapasitas indeks, model tanpa harga, perubahan batas hari/reset, serta batas format angka 999/1k/999M/1.0B. Pergeseran batas hari disimulasikan lewat epoch lokal masukan; tidak menguji perubahan zona waktu Windows atau file pengguna asli.

**A4/C01 · Koneksi idempoten.** `rtk cargo test -p zenlid-core claude_settings::tests` lulus 4 tes. Tes baru memastikan Connect kedua tidak menulis ulang, Disconnect menghapus hanya grup Zenlid, serta menjaga hook, statusLine, field lain dan urutan kunci. Profil pengguna tidak diubah; ini bukti sintetis.

**A4/C03 · Kompatibilitas sintetis.** Tes `claude_settings` mencakup versi CLI lama dan batas versi, path helper dengan spasi/Unicode, serta preservasi handler dan status line asing atau penolakan perubahan ambigu. `rtk cargo test -p zenlid-core claude_settings::tests` lulus: 4 tes. CLI nyata tidak dijalankan dan profil pengguna tidak diubah; kompatibilitas host aktual tetap belum terbukti.

**A4/C02 · Kegagalan simpan sintetis.** Tes memastikan JSON rusak, staging bentrok, lock eksklusif, dan atribut read-only menolak simpan tanpa mengubah konfigurasi. Dua save paralel dari snapshot sama menghasilkan tepat satu pemenang; tes snapshot basi tetap mencegah perubahan terbaru tertimpa. Lulus: `rtk cargo fmt --all -- --check`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (176 tes), dan build rilis MSVC. Belum diuji: DACL yang menolak akses dan writer dari proses terpisah.

**A6 · Settings, outline dan meter lintas host.** Sidebar dan palet dikembalikan ke gaya sebelumnya; subjudul yang menimpa heading dihapus (48–66 DIP bertumpuk pada y=64). Halaman Other agents menampilkan mark vektor Zenlid untuk Codex, Antigravity dan Oh My Pi. Notch memakai mark internal; ring luar berputar hanya untuk sesi `Working` yang tampil. Pratinjau gelap/terang dan `display.outline` bawaan aktif tetap ada. Outline notch 1 DIP memakai `#77777D`; kontras tinggi memakai warna teks sistem. Lulus `rtk cargo fmt --all -- --check`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (177 tes), dan build rilis MSVC ke `target/verify`. UI native belum ditinjau ulang secara visual.

**Bug · Hide fullscreen borderless.** Detektor lama menolak semua jendela ber-`WS_CAPTION`, walau client area menutup monitor. Kini deteksi memetakan client area ke koordinat layar dan memeriksa cakupan monitor; jendela biasa ber-caption tetap tidak lolos bila client area-nya lebih kecil. Tes `visibility::tests::borderless_window_only_suppresses_the_notch_on_its_own_monitor` mencakup kedua kondisi. Game nyata belum diuji manual.

**A5 · Ikon vektor agen dari SVG (K40).** Empat ikon agen aktif (`Claude`, `Codex`, `Antigravity`, `Omp`) dikonversi dari `assets/agents/*.svg` ke `Step::Cubic`/`Line`/`Move`/`Close` di `zenlid-core/src/icons.rs` dengan render fill-only even-odd di Direct2D dan GDI+ (Settings). `live_minimal` dan `live_compact` memakai `Renderer::orbit` (radius 7 DIP tanpa titik tengah) dengan ikon 8,5 DIP di dalamnya. SVG agen lain (`openai-chatgpt.svg`, `cline.svg`, `cursor.svg`, `opencode.svg`, `roocode.svg`) disimpan di `assets/agents/` untuk adapter berikutnya. Lulus: `rtk cargo fmt --all`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (177 tes), dan `rtk cargo build --workspace --release --target x86_64-pc-windows-msvc`. Tampilan piksel di desktop belum ditinjau ulang secara visual.

**P0-04/A6 · Notch dan Settings.** Screenshot pemilik menunjukkan sambungan outline bahu notch yang tampak berbintik, tanggal idle terpotong, dan jam bergeser dari pusat. Outline kini memakai satu path Direct2D 1 DIP yang dicache per geometri. CompactIdle menjaga tanggal di kiri, jam tepat di tengah, dan status/cuaca di kanan; fallback Compact dan CompactIdle tanpa dashboard juga memusatkan jam. Minimal tetap hanya menampilkan jam. Settings mengikuti palet desain; ikon navigasi menjadi monokrom, kecuali logo Claude resmi; kontrol tetap native. `rtk cargo fmt --all -- --check`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (178 tes), serta build release MSVC lulus. Visual pascaperubahan belum diverifikasi karena `orca status --json` melaporkan runtime `stale_bootstrap`, tidak terjangkau, dan `app.running: false`; tidak membuka Orca atau aplikasi pemilik.

**A6/P0-04 · Artefak transisi Settings.** Pengguna melaporkan artefak setelah mengganti halaman. Animasi memindahkan kontrol dengan `MoveWindow(..., false)`, lalu hanya menginvalidasi parent tanpa menghapus latar atau menjadwalkan paint child; jejak posisi lama dapat tertinggal. `page_offset` kini menjalankan `RedrawWindow` dengan `RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN` setelah seluruh kontrol dipindah. Lulus: `rtk cargo fmt --all -- --check`, `rtk cargo clippy -p zenlid-settings --all-targets -- -D warnings`, `rtk cargo test -p zenlid-settings` (3 tes), dan build release MSVC. Screenshot pascaperbaikan belum tersedia: Orca hanya menampilkan `Zenlid Preview`, bukan Settings; input background tidak didukung sehingga animasi tidak dipicu.

**A4/A5 · Model Oh My Pi dan status idle.** Fixture menunjukkan ID model dilaporkan terpisah dari provider kuota, ID tidak valid dibuang, dan pergantian model tidak memperpanjang sesi kerja. Notch nonminimal menampilkan `Idle` di kanan saat tidak ada status atau cuaca. Lulus: `rtk proxy cargo fmt --all -- --check`, `rtk proxy cargo test -p zenlid-core claude::tests` (19 tes), `rtk proxy cargo test -p zenlid-app idle_date_fits_centered_clock_columns` (1 tes), `rtk proxy cargo clippy -p zenlid-core -p zenlid-app --all-targets -- -D warnings`, dan `rtk proxy cargo build --workspace --release --target x86_64-pc-windows-msvc`. Profil host tidak diubah. Extension dan visual belum diuji pada sesi OMP nyata.

**Riset setup notch lintas agen.** [Code Island](https://github.com/rifqiakrm/code-island) mendokumentasikan pemasangan hook otomatis pada host terdeteksi, dengan cadangan dan preservasi konfigurasi. [CrewTower](https://crewtower.app/agents) membedakan event dari hook/plugin dengan deteksi proses saja. [NotchAgents](https://github.com/sakshamsaini12/NotchAgents) mendokumentasikan pemasangan hook Claude dari menu dan pembacaan data lokal untuk host lain. Ini perbandingan dokumentasi, bukan hasil menjalankan aplikasi. Untuk Zenlid, usul satu persetujuan setup, tanpa tombol per agen; status `Detected` tidak boleh memicu animasi kerja. Usul ini belum mengubah konfigurasi atau aturan produk.

**A4/A6 · Setup otomatis agen (K41).** Smoke test Settings native pada desktop dan profil Windows terisolasi: menolak persetujuan tidak menulis konfigurasi; mengizinkan memasang hook pada fixture Codex, Antigravity, dan Oh My Pi; pemindaian ulang mempertahankan isi dan waktu modifikasi hook; penghapusan global mematikan persetujuan dan menjaga data asing Codex. Claude diuji melalui fixture editor dan updater, bukan CLI asli. Lulus `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, 52 tes terarah core/helper/Settings/app, pemeriksaan sintaks extension dengan Node, dan `cargo build --workspace --release --target x86_64-pc-windows-msvc` (semua lewat `rtk proxy`). Belum diuji pada sesi agen nyata, termasuk tinjauan `/hooks` Codex dan pemuatan ulang extension Oh My Pi.

**A5/A6 · Model sesi dan logo Antigravity.** Fixture membuktikan model Codex berasal dari `model`, Antigravity dari `modelName` induk, dan Claude dari baris asisten terakhir pada log induk sesi yang ditampilkan (tanpa mengatribusikan model subagen). Extension Oh My Pi memakai `agent_start` dan `message_start`, bukan `model_select` dari Pi upstream; fixture Node mencakup fallback provider dan duplikasi. Notch minimal tetap rapat saat diam, lalu memberi ruang untuk model yang tersedia. Settings menggambar raster transparan dari SVG Antigravity untuk mempertahankan mask dan gradien; tes GDI+ pada 16 piksel mencakup area hangat, hijau, biru dan tepi transparan. Tidak ada pengujian terhadap profil agen nyata.

**A5 · Jam notch kompak.** Screenshot menunjukkan jam ikut berpindah ketika `Show project names` ditukar. Notch 500 DIP sekarang menambatkan jam pada 250 DIP; klip kiri membatasi label, judul musik, dan timer sebelum ruang jam. Detail OMP `Done` mempertahankan model yang telah diterima pada fixture dengan kedua mode nama proyek. Lulus fmt check, 24 tes dashboard, empat tes renderer, smoke native notch, Clippy `zenlid-app`, dan build release MSVC. Proses Zenlid yang aktif menggunakan build baru; sesi OMP pengguna tidak dihentikan.

**A2/A4 · Jalur event Oh My Pi.** `CLAUDE_CONFIG_DIR` sementara pada proses Zenlid membuat helper OMP dan listener memilih pipe berbeda. Codex, Antigravity dan Oh My Pi sekarang memakai pipe bersama per pengguna dan sesi Windows, terpisah dari pipe Claude yang tetap terikat profil. Profil uji kanonis Fase 0 mendapat pipe agen tersendiri. Fixture Windows membuktikan perbedaan profil Claude biasa tidak mengubah alamat OMP, event Claude ditolak di pipe agen, dan event OMP diterima. Lulus 30 tes terarah, fmt check, Clippy workspace dan build release MSVC. Build dan helper baru dipasang; keberadaan listener aktif diverifikasi tanpa mengirim event ke sesi pengguna.

### Bukti regresi dari fixture sintetis · 30 Desember 2026

**B1 · Lirik, model OMP dan outline.** Perbaikan menampilkan tujuh baris dengan indeks yang sama untuk sorotan dan klik. Jika posisi pemutar sementara tidak tersedia, baris terakhir bertahan tanpa sorotan atau seek sampai sinkron pulih. Settings Music menyimpan pilihan tiga/tujuh baris; tombol notch kini menyebut Earlier/Later dan langkah 100 ms. Event akhir OMP mengirim model final tanpa payload percakapan; dashboard memberi label bila model belum dilaporkan. Outline memakai geometri pecahan piksel, sementara region dan batas klik tetap terikat ke bentuk.

Lulus: `rtk proxy cargo fmt --all -- --check`, `rtk proxy cargo clippy --workspace --all-targets -- -D warnings`, `rtk proxy cargo test --workspace` (63 app, 105 core, 18 hook, 4 Settings, 1 startup app, 2 startup hook), fixture Node OMP, serta build release Windows x64. Tes native menemukan lalu memverifikasi perbaikan potongan region pada 77 DPI. Pembuktian memakai fixture sintetis. Lirik 10 lagu dan tampilan visual Settings pada sesi pemilik belum diuji. OMP lama perlu dimulai ulang agar memuat versi extension baru. M03 tetap menunggu pemilik.

**Update pemasangan · 30 Desember 2026.** Build release kedua lulus tes dan hash SHA-256 diverifikasi saat dipasang. Aplikasi PID 20052 berjalan dari path release dan screenshot notch berhasil diambil. `assets/agents/oh my pi.svg` kini menjadi sumber bentuk monogram; ikon di dalam ring diperbesar. File extension di disk diperbarui pukul 02:40:57, tetapi kelima proses OMP yang terlihat sudah berjalan sebelum waktu itu. Proses tersebut tidak dihentikan. Mereka harus dimulai ulang oleh pemilik setelah sesi aman untuk memuat perubahan metadata model. Fixture sintetis memastikan model dari `agent_end` juga sampai pada event selesai tanpa mengirim isi pesan.

**Warna ikon OMP · 30 Desember 2026.** Renderer Direct2D di notch dan GDI+ di Settings kini memakai gradient diagonal dari SVG asli: `#f84fcc` → `#9362f4` → `#00dbe4`. Tes pixel Settings memeriksa ketiga rentang warna; `cargo fmt`, Clippy, tes workspace, fixture OMP sintetis, dan build release lulus. Build terpasang dan Zenlid berjalan di PID 31476; screenshot menunjukkan OMP aktif. Ikon di notch tampak kecil pada screenshot, jadi verifikasi warna besar tersedia lewat tes pixel Settings. Backup binary sebelumnya: `target/installed-backup-20261230-030231`.
### Checklist menunggu pemilik

- [ ] P0-02: catat angka dan waktu reset CLI serta Claude Desktop berdampingan. Pemilik sudah melaporkan cocok pada profil asli.
- [ ] P0-03: uji hook di Claude Desktop.
- [ ] P0-04, U02/U05 dan W01–W03: `tools/Test-NotchClickThrough.ps1`, tukar dan cabut monitor, ubah DPI, uji layar penuh, kontras tinggi serta pemulihan setelah sleep.
- [x] A6: klik kiri dan kanan ikon tray secara fisik; Settings harus tampil di depan dan menu tertutup saat klik di luar. Dilaporkan aman oleh pemilik.
- [ ] P0-05: monitor 60/100 Hz dan penilaian visual.
- [ ] P0-06 dan A7: tentukan pengganti run satu jam B01–B03, yang tidak akan dijalankan sesuai [K23](KEPUTUSAN.md). Dua run B01 lama memakai binary sebelum perbaikan classifier.
- [ ] H04: kabar izin dari host nyata sampai frame pertama serta koeksistensi terminal dan Desktop lokal.
- [ ] M03: nyalakan lirik, putar 10 lagu, catat yang tidak pas atau tidak ditemukan.
- [ ] M01–M02: pergantian sumber, latensi dan kontrol di Spotify desktop, YouTube Music dan aplikasi tanpa metadata.
- [ ] A7: catat pemakaian harian 14 hari tanpa crash. Build dan simulasi tidak menggantikan pemakaian nyata. Pemakaian dengan akun asli dimulai 29 Desember 2026, jadi paling cepat selesai 12 Januari 2027.

**Default, auto-hide dan label agent · 30 Desember 2026.** Default scale 125%; nilai display yang sudah tersimpan tetap dihormati. Maximized apps dan borderless fullscreen windows memicu auto-hide; notch kompak mempertahankan nama host dan menampilkan model sekunder jika ruang cukup. Format, Clippy workspace, 195 tes dan release build `target/verify` lulus.

**Sumber limit CLI · 30 Desember 2026.** Claude CLI dan OMP adalah sumber terpisah: Claude dibaca lewat `claude auth status` dan `claude -p /usage`; provider yang dilaporkan OMP dibaca lewat `omp usage --json`. Diagnosis ini tidak menjalankan probe akun asli atau membaca kredensial. 

**Penutupan peek fullscreen · 30 Desember 2026.** Peek fullscreen sekarang menjalankan closing spring sebelum native window disembunyikan; dwell keluar tetap 400 ms. Format, Clippy workspace, 63 tes app, 1 tes startup dan release build `target/verify-next` lulus. Screenshot live belum diverifikasi karena runtime Orca tidak berjalan.

**OMP, lirik dan auto-hide fullscreen · 30 Desember 2026.** Respons OMP sukses tanpa report kini menghapus cache host; kegagalan CLI tetap mempertahankan bacaan terakhir. Settings Music punya default offset lirik ±5000 ms; negatif memajukan, positif menunda. Sorotan baris tersinkron kini fade/slide, sementara lirik tanpa timestamp diberi label unsynced. Auto-hide memeriksa semua jendela terlihat pada monitor, bukan hanya foreground. Format, Clippy, 65 tes app, 1 tes startup app, 107 core, 18 hook, 2 startup hook, 5 Settings dan release build `target/verify-final` lulus. Build dibuka, PID 18588. Output akun OMP asli tidak diprobe, jadi cache kosong yang teratasi belum membuktikan CLI tidak menyajikan laporan akun lama; screenshot Settings live belum diverifikasi karena runtime Orca tidak berjalan. 

**OMP · Semua report akun (fixture sintetis) · 30 Desember 2026.** Parser mempertahankan semua report valid per provider dan memberi label urut `Report n`; metadata identitas tidak dibaca. Quota overview menampilkan semua report OMP, termasuk saat provider yang sama punya sumber native; batas enam baris dihapus. Format, Clippy, 66 tes app, 1 tes startup app, 107 core, 18 hook, 2 startup hook, 5 Settings dan build release MSVC `target/verify-omp-all` lulus. OMP asli tidak dijalankan dan build tidak dibuka agar akun asli tidak disentuh; tampilan aktif sesi OMP belum diuji visual. 

**P0-04 · Peek dan kontrol Music.** Reveal dari hover sekarang retarget dari bentuk compact agar spring terlihat. Notifikasi sesi `Done`, `Permission`, dan `Failed` memunculkan notch idle-hidden selama 3 detik, lalu menjalankan dwell tutup 400 ms dan closing spring; fullscreen tertutup tidak ditembus. Tombol sound dan Lyrics sejajar dengan transport; hover sound membuka slider volume beranimasi, drag dan wheel mengatur volume. Lulus fmt check, Clippy workspace, 68 tes app, 1 startup app, 107 core, 18 hook, 2 startup hook, 5 Settings dan build release MSVC x64. Fixture sintetis saja; startup native lulus, pemeriksaan visual live belum dilakukan.
**P0-04 · Scroll lirik dan preview.** Wheel scroll kini bekerja pada lirik tersinkron dan tanpa timestamp; lirik tersinkron membuka di sekitar baris aktif, scroll menjangkau seluruh lagu, dan pergantian lagu mengembalikan follow. `--music-preview` memakai track/lirik sintetis tanpa runtime, listener, akun, atau jaringan. Preview sempat ter-hide oleh aturan fullscreen default; preview kini menonaktifkan suppression itu. Win32 melaporkan jendela visible dengan bounds `669,0,1251,442`. Format, Clippy, 69 tes app, 1 startup app, 107 core, 18 hook, 2 startup hook, 5 Settings dan build release MSVC x64 lulus; screenshot visual tidak diperiksa.
**Spot-check RAM preview sintetis.** `tasklist` mencatat `44,908 K` working set pada satu sampel setelah update visibilitas. Preview memakai fixture tanpa player, audio, atau artwork; ini bukan run benchmark B01–B03/O01–O06.

**P0-04 · Kontrol Music dan notifikasi saat tersembunyi.** Volume di kiri Shuffle, Lyrics di kanan; uji drag memeriksa slider tetap tampil saat melewati batas 0% dan 100%. Lirik tersinkron kembali mengikuti baris aktif setelah 5 detik tanpa scroll. Uji native membedakan jendela maximized dan borderless, memeriksa notifikasi bertahan 10 detik lalu menutup dengan pegas, serta menolak buka otomatis saat fullscreen. Format, Clippy workspace, 202 tes workspace dan build release MSVC x64 lulus. Game dan pemutar nyata tidak diuji manual.

**P0-04 · Tinggi hover Music.** Uji Music membuktikan panel tetap 280 DIP tanpa banner saat metadata tidak tersedia, pencarian berlangsung, atau layanan lirik offline. Panel menyediakan ruang baris setelah lirik ditemukan. Ukuran notch tertutup tidak berubah; pengaturan offset tetap di Settings → Music dan nilainya tidak ditampilkan di notch. Format, Clippy workspace, 70 tes app, 1 tes startup native, dan 5 tes Settings lulus. Tidak mengganti release yang sedang berjalan atau menguji Rustify langsung.

**P0-04 · Slider volume sejajar.** Slider muncul di antara ikon volume dan Shuffle pada baris transport, bukan sebagai popover di atas tombol. Uji hitbox memeriksa klik pada kedua ujung slider dan pemisahannya dari tombol transport. Uji drag memeriksa batas 0% dan 100%. Format, Clippy workspace, 71 tes app, startup native, dan build release MSVC x64 lulus. Release terbaru dibuka dalam mode Live. Tampilan slider belum diperiksa manual.

**A4 · Identitas sesi OMP.** Screenshot pemilik sebelum penggantian build menunjukkan sesi `Oh My Pi` berstatus `Working` dengan model terisi. Bridge terpasang cocok byte demi byte dengan template untuk helper release. Tidak ada perubahan hook, akun, atau model; event live setelah penggantian build belum diperiksa.

**A5 · View pada banner selesai.** Klik View mengakui satu banner `Finished`, memudarkannya dan membuka sesi di Agents tanpa menghapus hasil `Done`. Fixture OMP memeriksa target banner langsung lepas meskipun masih hover. Uji antrean memastikan kabar selesai berikutnya dan permintaan izin tetap ada. Format, Clippy workspace, 206 tes workspace dan build release MSVC x64 lulus. Release dibuka dalam mode Live; klik pada notifikasi OMP nyata belum diperiksa.

**A5 · Agen yang sudah keluar.** Screenshot pemilik menunjukkan Codex di notch setelah prosesnya tidak ada. Dua jalur bisa menampilkannya: kuota agen pertama saat tidak ada sesi, dan sesi yang tidak mengirim `SessionEnd`. Notch tertutup kini hanya menampilkan agen yang punya sesi. Sesi Codex, Antigravity dan Oh My Pi dilepas setelah prosesnya terlihat lalu hilang; Claude Code dikecualikan karena nama prosesnya tidak pasti. Judul panel kuota tanpa sesi menjadi `Limits`. Nama model hanya tampil di panel.

**M01 · Music saat dibuka di atas jendela maximized.** Startup mengirim status sembunyi ke worker Music, sehingga worker tidur dan tidak dibangunkan. Startup kini mengirim status mendengarkan. Format, Clippy workspace, 209 tes workspace dan build release MSVC x64 lulus. Release dibuka dalam mode Live. Uji visual kedua perbaikan belum terbukti: layar pemilik sedang penuh sehingga notch diblokir, sesuai aturan.

**A3/A4 · Kuota semua agen dan tiga adapter baru (K42).** Tombol `Limits` di Agents menampilkan kuota semua agen tersambung saat ada sesi; uji memeriksa tombol, gulir sebelas baris, dan tinggi panel maksimum. OpenCode 1.19.6 dan 2.7.0 serta Pi 1.8.0 asli dijalankan dengan server model palsu di folder sementara. Yang terbaca pada OpenCode: mulai, izin diminta dan dijawab, selesai, dibatalkan, gagal, dihapus, dan model. Uji OpenCode 2 dengan dua folder menemukan event tanpa lokasi; plugin kini memeriksa pemilik sesi, dan nama proyek keduanya benar. Pi: mulai, selesai, gagal, keluar. Cursor baru diuji dengan payload contoh dari dokumentasi. Instalasi `opencode-ai` di PC pemilik rusak: hanya folder sementara npm yang tersisa, tanpa perintah `opencode`.

**A5 · Hover saat game.** Notch tersembunyi tidak lagi terbuka saat game menyembunyikan kursor. Kursor yang terlihat di tengah tepi atas tetap membukanya, sesuai arahan pemilik sebelumnya. Belum diuji di game nyata.

**A3 · Satu baris per akun di Limits.** Kuota akun OMP tampil di bawah pemiliknya dengan label `OMP account n`. Akun yang sama tidak diulang jika reset mingguan berselisih paling banyak 5 menit dan pemakaian paling banyak 5 poin. Screenshot pemilik menunjukkan enam baris menjadi empat. Gulir di atas tujuh baris hanya diuji dengan fixture.

**P0-04 · Notch menutup sebelum tersembunyi.** Saat aplikasi mulai menutupi layar, notch bertahan 1,2 detik lalu masuk ke tepi atas. Tutup karena idle dan setelah hover memakai gerak akhir yang sama. Uji memeriksa jeda, gerak masuk, dan balik arah; uji native memeriksa urutan tutup sampai hilang. Format, Clippy workspace, 215 tes workspace dan build release MSVC x64 lulus. Release dibuka dalam mode Live; gerak di layar belum dilihat langsung dan belum diuji di game.

**A6 · Settings: transisi, tab, bunyi dan latar.** Screenshot pemilik menunjukkan latar keterangan keluar dari kartu di Agents dan Music. Kartunya diperbaiki, dan sebuah tes kini memeriksa semua kontrol di setiap halaman terhadap tepi kartu. Transisi halaman lama memindahkan setiap kontrol satu per satu; kini satu gambar halaman yang bergerak. Tab diurutkan dengan seret atau Alt+Up/Alt+Down. Build rilis dijalankan di desktop Windows terpisah dengan profil sementara: enam halaman difoto, seret mengubah urutan tanpa mengubah sakelar, klik tetap mengubah sakelar, volume dan urutan tersimpan. MP3 12 detik dan WAV Windows terbuka dan selesai diputar pada volume 0 lewat perintah pemutar yang sama; suara nyata belum didengar.

**M01 · Lirik saat memuat.** Teks `Looking on LRCLIB.net…` diganti ring berputar dan `Loading…`. Belum dilihat langsung.

**A5 · Huruf kecil di notch.** Pada Size 100%, teks 11 DIP tampil sekitar 9 px tetapi memakai bentuk huruf untuk 11 px. Ukuran optik kini mengikuti ukuran sebenarnya; hurufnya sekitar 3% lebih lebar dan lebih terbuka. Format, Clippy workspace, 217 tes workspace dan build release MSVC x64 lulus.

**A2/A3/A6 · Notch, bunyi, Settings, font dan logo (K44, K45).** Ring kini hilang saat agen berhenti; limit menempel di nama agen; cuaca tampil di sisi kanan dan bisa dipilih di Settings › Display; notch muncul lagi dari tepi atas. Penyebab volume alert baru berubah setelah dilepas: volume dikirim sekali di awal pemutaran, dan bunyi baru ditolak selama yang lama berjalan. Volume Music sebelumnya mati jika satu app punya lebih dari satu aliran suara, dan tiap langkah memindai ulang semua aliran. Kini semua aliran app itu diatur langsung. Ini belum dicoba dengan browser atau pemutar nyata.

Notch dirender ke gambar oleh renderer asli dengan data buatan: tujuh susunan tertutup pada 77 dan 192 dpi serta panel Agents, Music, Timer dan kosong. Settings build rilis dijalankan di desktop Windows terpisah dengan profil sementara: sakelar dan teks tersimpan sendiri, ukuran 900 ditolak dengan penjelasan, perubahan notch pada saat yang sama tetap ada, dan menutup langsung menyimpan nilai terakhir. Perintah volume pada file yang sedang diputar mengubah nilainya. Animasi muncul di layar, bunyi baru, dan tampilan tray belum dilihat atau didengar.

CI pada `c1ba941` merah karena Windows membatasi ukuran jendela uji di satu layar kecil. Tes kini melewati batas itu; hasilnya di CI belum terbukti. Format, Clippy workspace, 221 tes workspace dan build release MSVC x64 lulus. Exe notch tumbuh dari 1,67 ke 2,07 MB karena font.

**A2 · Notch lebih besar, cuaca dan logo.** Screenshot pemilik menunjukkan cuaca hilang saat dua agen berjalan; aturan itu dihapus dan cuaca punya tempat tetap di kanan. Notch tertutup menjadi 600 × 38, ikon agen 11,5 menjadi 14,5, dan Size pemilik dinaikkan dari 100% ke 125%. Logo diganti wajah dengan notch dan mata terpejam karena versi pertama mirip tombol daya. Render native dengan data buatan memeriksa enam susunan; tampilan di layar pemilik belum dilihat.

**M01 · Volume di dalam pemutar (K46).** Screenshot pemilik menunjukkan notch 100% sementara Rustify sekitar 20%: notch hanya mengatur volume Windows. Rustify membuka slider `Volume` lewat aksesibilitas Windows. Pekerja media asli dijalankan terhadap Rustify yang sedang memutar lagu: notch membaca 11,4%, naik ke 14,4%, slider di Rustify terbaca 14,4%, lalu dikembalikan. Spotify desktop dan Apple Music belum dicoba.

**A3 · Baca ulang di Limits.** Pemilik logout dari satu akun Claude di OMP dan barisnya tetap tampil. Bacaan akun disimpan di memori sampai jadwal berikutnya: 5 menit saat ada agen bekerja, 30 menit saat diam. Header Limits kini punya tombol baca ulang dengan ring selama menunggu, paling lama 2 menit. Dokumentasi OMP menyebut `omp usage` hanya melaporkan akun yang masih login; perintah itu tidak dijalankan sendiri untuk memeriksanya, dan pemilik mengonfirmasi barisnya hilang setelah build ini dibuka. Jika `omp usage` gagal, bacaan lama tetap tampil.

**A2 · Lebar notch mengikuti isi.** Screenshot pemilik menunjukkan ruang kosong di samping judul pendek karena lebar tertutup dipatok 600. Kini lebarnya diukur dari teks yang tampil. Render native memeriksa judul pendek, sedang, terlalu panjang, tanpa jam, tanpa agen, dan enam agen. Perubahan lebar saat lagu berganti belum dilihat langsung.

**A2/A6 · Notch rapat, maskot dan gaya jam (K47–K49).** Pemilik menilai notch masih terlalu lebar di kedua sisi. Sebelumnya sisi pendek ikut selebar sisi panjang supaya jam di tengah. Kini tiap sisi hanya selebar isinya: dengan data contoh, musik + agen + cuaca menjadi 468 DIP, tanggal + jam + cuaca 268, tanggal + jam + `Idle` 244. Render native memeriksa enam susunan, lima gaya jam, pil dan Minimal notch pada 96 dan 192 dpi. Aplikasi rilis dijalankan di desktop Windows terpisah dengan jeda idle 1 menit: bentuk berubah ke 128 × 58, bertahan sekitar 1,6 detik, lalu masuk ke tepi atas dan hilang. Uji yang sama memperlihatkan notch melebar ke 600 sesaat ketika mulai; ukuran awalnya kini 264. Maskot di atas game atau video layar penuh belum dilihat langsung.

**A3 · Pemakaian token tidak bisa dibuka.** Baris Claude Code di Limits hanya bisa diklik saat tidak ada sesi sama sekali, jadi satu sesi agen apa pun mematikannya. Baris itu kini selalu membuka token hari ini, token 7 hari dan kedua limit, dan jumlah hari ini juga tampil di barisnya. Klik satu sesi di daftar langsung membuka detailnya, dan detail tidak lagi pindah ke sesi lain saat ada event baru. Token tetap hanya untuk Claude Code karena agen lain tidak melaporkannya.

**A5 · Weather dan System bergerak (K50).** Tujuh kondisi langit dirender: cerah, malam, berawan, hujan, badai, salju dan kabut. Pada 120 dpi satu bingkai memakan 2,7–3,8 ms CPU untuk hujan dan 3,8 ms untuk System, atau sekitar 8–11% dan 6% dari satu inti selama halamannya terbuka. Garis grafik System digambar sebagai satu jalur; sebelumnya 4,9 ms. Penghitung jaringan memakai adaptor tersibuk dan belum dibandingkan dengan Task Manager.

**A6 · Animasi Settings.** `AnimateWindow` dipakai pada jendela komposit tanpa bilah judul dan pemilik tidak melihat gerak apa pun. Gantinya diukur dari luar proses: transparansi naik 0 → 255 dan posisi naik 22 px dalam sekitar 260 ms saat dibuka, lalu 255 → 0 dalam 140 ms saat ditutup.

**R1 · Installer dan pembaruan (K51, K52).** `Zenlid-Setup.exe` diuji di desktop terpisah dengan folder profil sementara: pasang, jalankan, hook OMP terpasang ke salinan itu, perbarui saat aplikasi berjalan (proses lama selesai, proses baru muncul), lalu copot. Setelah dicopot tidak ada sisa berkas program, hook, pintasan, entri startup atau daftar aplikasi, dan setelan tetap ada. Pembaruan mengikuti pengalihan GitHub dengan unduhan publik 579 KB: hash benar diterima, hash salah ditolak dan berkasnya dihapus. **Check for updates** menghubungi GitHub dan melaporkan versi terbaru. Belum diuji: PC lain, pembaruan dari rilis Zenlid sungguhan karena belum ada, dan SmartScreen. Exe tidak ditandatangani.
