# Temuan pengujian Zenlid

[Prosedur Fase 0](FASE-0.md) · [Matriks pengujian](PENGUJIAN.md)

**27 Desember 2026 · P0-01 lulus di Windows lokal dan GitHub Actions.** Tanda — berarti belum ada pengukuran. Referensi teknis tidak dianggap bukti eksekusi.

## Ringkasan Fase 0

| Tugas | Bukti yang diperlukan | Status | Referensi hasil |
| --- | --- | --- | --- |
| P0-01 | Workspace, format, Clippy, tes, release dan CI Windows | Lulus | [Hasil P0-01](#p0-01--workspace-dan-ci-windows) |
| P0-02 | Meter, kecocokan host, biaya, waktu dan memori CLI | Meter CLI terbukti; pembandingan host tertunda | [Hasil P0-02](#p0-02--pemeriksaan-awal-sumber-limit) |
| P0-03 | Hook CLI dan Desktop, sumber sesi, privasi serta sampel JSONL | Transport sintetis terbukti; host nyata belum diuji | [Hasil P0-03](#p0-03--transport-event-sintetis) |
| P0-04 | Tiga keadaan, klik tembus, fokus dan DPI | Prototipe berjalan; uji desktop lanjutan tertunda | [Hasil P0-04](#p0-04--prototipe-notch-native) |
| P0-05 | Spring, perubahan target, 165 Hz dan status diam | Animasi berjalan di 165 Hz; pengukuran present tertunda | [Hasil P0-05](#p0-05--animasi-bentuk-notch) |
| P0-06 | Private working set, CPU dan ukuran binary | Run dengan listener demo tidak memenuhi kondisi baseline | [Pengukuran P0-06](#p0-06--baseline-diam-prototipe) |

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

**Konteks untuk melanjutkan.** Jalur ini hanya menerima sesi demo dan dua jenis event tersebut. Belum ada konfigurasi hook, integrasi CLI/Desktop, keputusan izin, korelasi beberapa sesi, atau pembacaan transkrip. Uji host nyata dan latensi dari dialog host masih tertunda. Kontrol demo tersedia di [README](../README.md#send-a-synthetic-event).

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
