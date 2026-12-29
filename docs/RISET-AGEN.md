# Riset Zenlid 1.6 · Aktivitas beberapa agen AI

**27 Desember 2026 · Riset dokumentasi publik · Belum diuji pada Windows 11**

[Cara WacOS membaca sesi Claude lokal dan pilihan untuk Zenlid](WACOS-CLAUDE.md)

**Rekomendasi.** Jadikan `Agents` satu halaman untuk semua sesi lokal. Setiap kartu mewakili satu pekerjaan induk. Tampilkan nama aplikasi yang menjalankan pekerjaan, alias sesi, status dan durasi. Nama proyek hanya muncul bila pengguna mengaktifkannya. Persentase hanya muncul bila sumber kuota yang sesuai tersedia. Di sebelah kiri, informasi musik tetap menetap.

Contoh pentingnya pemisahan ini adalah Antigravity yang menjalankan model Claude. Kartu itu tetap bernama `Antigravity`. Memilih model Claude di dalam aplikasi lain tidak membuktikan bahwa kuotanya sama dengan akun Claude Code.

## 1. Apa yang masuk akal didukung?

**Terdokumentasi** berarti penerbit menjelaskan mekanismenya. **Uji** berarti interoperabilitas versi Windows, akun, latensi atau ketersediaan field belum dibuktikan. Label tidak menyatakan Zenlid sudah berfungsi.

| Host | Sinyal mulai dan akhir | Perlu perhatian | Sumber meter yang diteliti |
| --- | --- | --- | --- |
| Claude Code CLI | `UserPromptSubmit`, `Stop`, `StopFailure`, `Interrupt` | `PermissionRequest` dan pertanyaan yang dikenali. Notification sebagai cadangan | Laporan `/usage` bersyarat atau status line opt-in |
| Claude Desktop, Code lokal | Uji event yang sama pada sesi lokal | Verifikasi terpisah dari CLI | Cocokkan akun dan paket sebelum menggunakan meter CLI |
| Codex CLI | `UserPromptSubmit`, `Stop`, `Interrupt`, `SessionEnd` | `PermissionRequest` untuk persetujuan yang dicakup | Codex App Server `account/rateLimits/read` jika didukung |
| Codex Desktop, agen lokal Windows | Konfigurasi hook dan peninjauan tersedia. Uji event per build | Uji apakah permintaan tertentu mencapai helper | Uji kecocokan konteks akun. Jangan menebak dari proses yang terbuka |
| Antigravity App, CLI dan IDE mandiri | `PreInvocation`, aktivitas alat dan `Stop` dengan `fullyIdle` | Daftar hook native yang ditinjau belum memberi event khusus permintaan izin | `agy usage --json` untuk konteks CLI yang sesuai |
| Gemini CLI | `BeforeAgent` dan `AfterAgent` | `Notification` jenis `ToolPermission` | Belum dipilih untuk riset ini |
| GitHub Copilot CLI | `userPromptSubmitted`, `agentStop`, `sessionEnd` | Jangan menyimpulkan izin dari `preToolUse` | Belum dipilih untuk riset ini |
| Klien lain | Uji dukungan hook portabel atau API event resmi per versi | Hanya untuk sinyal eksplisit | Tampilkan status saja bila meter tidak tersedia |

Sesi browser biasa, proses AI yang sekadar terbuka, tugas cloud, SSH dan agent yang berjalan di WSL membutuhkan bukti sendiri. Jangan memberi label Working dari nama proses, konsumsi CPU atau judul window. Tampilkan hanya integrasi yang didukung di **Agent setup**; agen lain tidak membuat kartu dari deteksi proses atau SVG.

## 2. Codex CLI dan Codex Desktop

### Jalur utama untuk aktivitas lokal

[Dokumentasi hooks Codex](https://learn.chatgpt.com/docs/hooks) membedakan konfigurasi tingkat pengguna, proyek tepercaya dan plugin. Jalur pengguna pada Windows dengan lokasi bawaan adalah `%USERPROFILE%\.codex\hooks.json`. Bila `CODEX_HOME` dipilih, gunakan lokasi aktif. Deklarasi inline di `config.toml` juga ada. Satu sumber pemasangan per integrasi menghindari event ganda.

- **CLI.** Pengguna meninjau hook melalui `/hooks`. Definisi berubah dapat memerlukan persetujuan ulang. Tampilkan `Needs review` bila ada bukti yang sesuai. Jangan mengubah persetujuan secara otomatis.
- **Desktop.** Dokumentasi menyebut peninjauan hook plugin di composer atau `Settings › Hooks`. Uji plugin dan konfigurasi lokal secara terpisah, jangan memasang keduanya sekaligus. [Panduan Windows](https://learn.chatgpt.com/docs/windows/windows-app) membedakan agen native dan WSL. Mulai dari native. Jangan menyamakan seluruh percakapan aplikasi desktop dengan sesi Codex lokal.
- **Atribusi.** `session_id` dan `turn_id` yang tersedia berguna untuk korelasi. `SessionStart.source` menjelaskan startup, resume atau fork, bukan aplikasi pengirim. Jika tidak ada penanda tepercaya, gunakan `Codex · Local`. Jangan menebak host dari model, folder atau parent process.

| Peristiwa | Interpretasi Zenlid | Batas |
| --- | --- | --- |
| `SessionStart` | Sesi dikenali, belum tentu sibuk | Resume dapat berasal dari sesi lama |
| `UserPromptSubmit` | Awal giliran, mulai penghitung durasi | Jangan simpan prompt |
| `PreToolUse` / `PostToolUse` | Aktivitas selama giliran | Pertahankan waktu awal. Jangan anggap setiap alat meminta izin |
| `PermissionRequest` | `Needs review`, prioritaskan di depan | Jawab di Codex. Jangan menyimpan input alat |
| `SubagentStart` / `SubagentStop` | Status anak di dalam kartu induk | Berakhirnya anak tidak mengakhiri induk |
| `Stop` | Giliran mencapai akhir respons | Lanjutkan bila ada giliran baru. Tidak membuktikan pengujian proyek berhasil |
| `Interrupt` / `SessionEnd` | `Interrupted` atau hapus sesi aktif | Berpindah tab tidak selalu menutup sesi |

**Output helper harus mengikuti kontrak host.** Codex mengharapkan JSON saat `Stop` berhasil. `Interrupt` mendukung keluar tanpa output. Antigravity juga memiliki aturan JSON per event. Jangan menyalin aturan stdout kosong milik helper Claude ke semua adapter. Untuk setiap event uji bentuk netral, ketiadaan output tambahan, tidak adanya kelanjutan giliran dan tidak berubahnya dialog host. Jangan aktifkan event bila efek netral belum terbukti.

### Jalur terpisah untuk kuota

[Codex App Server](https://learn.chatgpt.com/docs/app-server) mendokumentasikan handshake `initialize` dan `initialized`, pembacaan `account/rateLimits/read` serta notifikasi `account/rateLimits/updated`. Usulan uji memakai koneksi stdio lokal terisolasi dengan identitas akun yang sudah dipilih pengguna. Jangan membuka port. Jangan memulai atau melanjutkan thread hanya untuk observasi. Jangan mengakses file login atau meminta operasi penukaran kredit.

1. Gunakan `rateLimitsByLimitId` saat tersedia. `rateLimits` dapat mewakili bucket yang sama, sehingga keduanya tidak dijumlah.
2. Baca `primary` dan `secondary` bila ada. Ambil `windowDurationMins`, `usedPercent` dan `resetsAt` dalam detik Unix. `primary` tidak selalu lima jam. Contoh 15 menit dan 25% menjadi `15m 25% used`.
3. Saat durasi hilang, tampilkan `Usage` tanpa label waktu rekaan. Saat kuota gagal, pertahankan status dan durasi. Bedakan token akun, token thread, kapasitas konteks, sisa kredit dan pemakaian jendela.
4. `thread/tokenUsage/updated`, `thread/status/changed` dan `turn/completed` berguna pada thread yang memang disubskripsi oleh koneksi yang sah. Membuka server baru tidak membuktikan bahwa seluruh sesi CLI atau Desktop lain terlihat. Gunakan hook untuk sesi independen.
5. Ukur overhead server bersama proses anak. Awali dengan refresh manual. Jangan menahan server terus hidup hanya untuk menampilkan angka lama bila total penggunaan memori terlalu besar.

Bandingkan dengan [perintah UI resmi Codex](https://learn.chatgpt.com/docs/developer-commands) yang tersedia pada build uji. `/status`, `/usage` dan status line dapat menampilkan metrik berbeda. Cocokkan satuan dan rentang yang sama.

## 3. Claude Code dan Desktop lokal

Pertahankan fitur PRD sebelumnya. [Hooks Anthropic](https://code.claude.com/docs/en/hooks) menyediakan sinyal giliran, alat, kegagalan dan permintaan keputusan. Prioritaskan `PermissionRequest`. Pemberitahuan `permission_prompt` bisa tiba sekitar enam detik kemudian dan dapat menggandakan kabar. Satu permintaan yang dikenali menghasilkan satu bunyi.

[Laporan SDK](https://code.claude.com/docs/en/agent-sdk/typescript) menjelaskan `usage_report` eksperimental yang bergantung pada sesi dan paket. [Status line](https://code.claude.com/docs/en/statusline) dapat kehilangan salah satu jendela dan memerlukan respons awal. Keduanya berbeda dari hitungan token JSONL. Uji [Desktop lokal](https://code.claude.com/docs/en/desktop) sendiri dan bersamaan dengan terminal. Chat biasa tidak mendapat kartu Code hanya karena akun yang sama.

## 4. Antigravity App, CLI, dan IDE

[Hook native Google](https://antigravity.google/docs/hooks/) memakai nama field camelCase. Lokasi workspace `.agents/hooks.json` dan global `~/.gemini/config/hooks.json` dapat digunakan bersama oleh beberapa klien. Uji host satu per satu. Pada Windows perintah hook native melewati `cmd.exe`. Hanya gunakan definisi helper tetap yang ditinjau. Jangan membentuk perintah dari isi pesan.

- `conversationId` menunjukkan percakapan. Gunakan `rootConversationId` untuk keluarga induk dan anak. Jangan meneruskan `lastUserInput`, isi alat, hasil alat, lokasi artefak atau transkrip.
- `PreInvocation` menunjukkan permintaan model. Banyak panggilan model bisa terjadi dalam satu pekerjaan. `PostInvocation` tidak mengakhiri pekerjaan. Jangan mengulang timer atau memajukan kartu setiap panggilan.
- `Stop` dengan `fullyIdle=false` menjadi `Background` jika masih ada pekerjaan. Jangan membunyikan Done. Bila tidak ada konfirmasi akhir setelahnya, kedaluwarsa menjadi `Status unknown`. Jangan berasumsi event kedua pasti dikirim.
- Jika `fullyIdle=true`, periksa `terminationReason`. Bedakan `ERROR`, `USER_CANCELED`, batas eksekusi dan akhir normal. Jika error dan pekerjaan latar bersamaan, pertahankan penanda error serta konteks Background. Jangan memetakan kegagalan satu alat menjadi kegagalan seluruh sesi.
- Hook `PreToolUse` menyatakan rencana penggunaan alat. Itu tidak membuktikan dialog izin muncul. Jangan memaksa dialog agar Zenlid memperoleh status Waiting.

[Kuota Antigravity CLI](https://antigravity.google/docs/cli/commands/usage/) mendokumentasikan `agy usage --json` tanpa membuka TUI. Ini kandidat yang lebih tepat untuk diuji daripada membaca teks layar. Perintah tidak tersedia saat login dengan Gemini API key. Format JSON aktual perlu disampel per versi. Pertahankan kelompok model, jenis jendela, nilai tersisa dan reset. Jika angka merupakan jumlah tersisa, tulis `12 left`. Hanya persentase tersisa yang diketahui semantiknya boleh dikonversi menjadi persen terpakai. Jangan membagi saldo kredit dengan kuota token.

## 5. Menambah agen berikutnya

[Agent Plugins](https://agent-plugins.org/plugin-authors/hooks) memberi kosakata portabel untuk klien yang mendukungnya. Antigravity App juga mendokumentasikan pilihan ini. Uji versi dan event yang tersedia sebelum memasang. Hindari pendaftaran native dan portabel sekaligus untuk sesi yang sama.

[Gemini CLI](https://geminicli.com/docs/hooks/reference/) dan [GitHub Copilot CLI](https://docs.github.com/en/copilot/concepts/customizations/hooks) adalah kandidat berikutnya. Untuk setiap host baru, catat lima kemampuan terpisah, yaitu aktivitas, identitas induk, perhatian, kuota dan statistik. Status dukungan tiap kemampuan harus bisa bernilai tersedia, tidak tersedia, belum teruji atau dinonaktifkan.

**Syarat menambahkan adapter** meliputi sumber resmi yang dapat diperiksa, versi uji tercatat, identitas sesi stabil, keluaran hook pasif yang terbukti, pemutusan tanpa merusak konfigurasi lain, dan pengujian bahwa tidak ada isi percakapan pada pipe atau log. Bila hanya dua kemampuan terbukti, rilis hanya dua kemampuan itu.

## 6. Data minimum lintas host

| Objek | Identitas | Aturan |
| --- | --- | --- |
| Kartu | Provider, konteks profil lokal dan ID sesi induk | Gunakan ID lokal sementara untuk UI. Folder sama tidak menyatukan pekerjaan |
| Giliran | Kunci kartu dan turn ID, atau generasi penerima bila tidak tersedia | Sinyal lama tidak boleh menutup giliran baru. Tandai konflik bila urutan tidak dapat dipastikan |
| Anak | Kunci kartu dan ID anak | Jangan membuat kartu tambahan secara default |
| Perhatian | Kunci giliran dan permintaan yang dapat dikorelasikan | Prioritas FIFO lintas provider. Jika identitas ambigu, arahkan ke host |
| Meter | Provider, konteks akun, bucket, scope dan jendela | Cache di tingkat akun. Dua kartu memakai satu meter tanpa menggandakan biaya |
| Asal | CLI, Desktop, App, IDE atau Unknown | Metadata tampilan. Berbeda asal saja tidak cukup untuk memecah sesi yang sama |

**Kasus keputusan.** Dua proyek berbeda pada Codex CLI dan Desktop harus tampil sebagai dua kartu bila sesi induknya berbeda. Bila satu sesi yang sama terlihat dari kedua host dalam konteks profil yang terverifikasi, tampilkan satu kartu. Bila bukti untuk menyatukan sesi ambigu, jangan menggabungkan data privat, jangan menggandakan suara dari event identik yang dapat dibuktikan, dan tampilkan asal sebagai tidak pasti.

## 7. Urutan validasi yang disarankan

1. Gunakan event sintetis tiga agen untuk membuktikan pergantian kartu, interupsi dan privasi tanpa akun.
2. Uji Claude Code dan Codex CLI pada dua sesi Windows native. Buktikan bahwa hook pasif tidak menyentuh isi prompt dan tidak mengubah keputusan.
3. Tambahkan masing-masing Desktop secara terpisah. Catat bila event bisa diterima tetapi asal tidak dapat dibedakan.
4. Uji Antigravity App, CLI dan IDE secara terpisah, lalu bersama. Prioritaskan kasus Background dan sesi berantai.
5. Uji kuota tiap provider secara independen, diikuti konsumsi total memori dan CPU. Jangan menjadikan kegagalan meter sebagai alasan mematikan kartu aktivitas.
6. Setelah ada bukti, pilih Gemini CLI, Copilot CLI atau klien portabel berdasarkan kebutuhan harian. Penambahan host tidak mengubah tata letak dasar.
