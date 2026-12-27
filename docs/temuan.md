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
| P0-05 | Spring, perubahan target, 165 Hz dan status diam | Interval present di 165 Hz terukur dan diperbaiki; sebagian refresh masih terlewat, 60/100 Hz dan penilaian pemilik tertunda | [Hasil P0-05](#p0-05--animasi-bentuk-notch) |
| P0-06 | Private working set, CPU dan ukuran binary | B01 lulus pada 1 dari 3 run yang dibutuhkan; baseline belum lengkap | [Pengukuran P0-06](#p0-06--baseline-diam-prototipe) |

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

**Konteks untuk pekerjaan berikutnya.** Kriteria P0-01 terpenuhi. Tugas berikutnya adalah P0-02 setelah pemilik memberi izin. Belum ada probe akun, pemasangan hook, adapter, UI, atau pengukuran performa. Ukuran di atas hanya ukuran executable titik masuk minimal. Bukti RAM, CPU, fokus, DPI, klik tembus dan kelancaran 165 Hz masih menunggu pengujian native.

## P0-02 · Pemeriksaan awal sumber limit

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

Tes core juga mencakup `SessionEnd` sebelum sesi terlihat, pesan lama yang menyusul prompt baru, notifikasi ganda saat hasil alat dalam perjalanan dan kapasitas riwayat terpisah dari sesi aktif. RTK: format, Clippy, 12 tes Claude, 3 tes pustaka hook, 1 tes startup, 5 tes aplikasi dan build rilis MSVC lulus. Batas bukti: riwayat 64 ID yang berakhir hanya di memori proses. Waktu mulai helper bukan bukti identitas giliran host; perubahan jam sistem dan event lama yang baru dikirim host belum dapat dibedakan secara andal.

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

Prototipe memakai data media dan sesi sintetis. Win32 menjalankan message loop yang menunggu pesan dan memakai timer satu kali untuk hover 200 ms dan keluar 400 ms. Direct2D menggambar ke HWND dan DirectWrite merender teks. Window region mengikuti ukuran fisik sehingga sudut bawah dapat ditembus hit test. Ukuran dipisahkan ke `zenlid-core`; crate `windows` hanya dipakai pada target Windows untuk aplikasi. DirectComposition, animasi dan host nyata masih tertunda.

| Pemeriksaan pada Windows 11 x64 | Hasil |
| --- | --- |
| `cargo fmt --all -- --check` dan `cargo clippy --workspace --all-targets -- -D warnings` | Lulus tanpa peringatan |
| `cargo test --workspace` | Tiga tes lulus. Smoke test membuat HWND dan menggambar tiga bentuk. Tes core memeriksa geometri simulasi pada DPI 96, 120 dan 144. Helper tetap keluar tanpa keluaran |
| `cargo build --workspace --release --target x86_64-pc-windows-msvc` | Lulus. `zenlid.exe` 132.608 byte dan `zenlid-hook.exe` 105.472 byte |
| `cargo check --locked -p zenlid-core --target x86_64-unknown-linux-gnu` | Lulus sebagai pemeriksaan kompilasi portabel |
| Jendela terlihat pada DPI 96 | Ukuran aktual 440 × 32, 480 × 72, dan 540 × 304. Pesan klik sintetis memicu perubahan bentuk. Pada ketiganya, `WindowFromPoint` mengenai notch di bawah tengah dan mengenai jendela uji dari proses lain di kedua sudut bawah |
| Fokus | Foreground window tetap sama saat prototipe terlihat dan berpindah bentuk dengan pesan sintetis. `WM_MOUSEACTIVATE` mengembalikan `MA_NOACTIVATE` |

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

## P0-05 · Animasi bentuk notch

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
