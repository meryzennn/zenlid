# Kontrak data dan pemulihan

[Beranda](../README.md) · [Privasi](PRIVASI.md) · [Kasus uji](PENGUJIAN.md)

Semua contoh adalah fixture sintetis. Gunakan contoh ini untuk tes parser tanpa membuka akun Claude. Data dari proses lain tidak boleh menjadi perintah untuk Zenlid.

## Profil data 1.6

Bagian 1–3 menjelaskan adapter Claude v1. Gunakan [kontrak lintas host](RISET-AGEN.md) sebagai model internal sebelum menentukan perubahan wire format. Jangan menerka provider dari JSON tanpa asal adapter yang tervalidasi. Untuk data baru, bedakan versi pesan pipe dari versi konfigurasi. Pesan v1 hanya diterima lewat jalur Claude yang teridentifikasi.

| Input lokal sintetis | Hasil yang diharapkan |
| --- | --- |
| Codex, scope A, sesi 7, turn 3, Stop sesudah turn 4 dimulai | Turn 4 tetap aktif |
| Claude, scope A, sesi 7 dan Codex, scope A, sesi 7 | Dua kartu. ID sama lintas provider tidak menunjukkan sesi sama |
| Antigravity, anak 9, induk 7, Stop anak | Induk tetap aktif |
| Satu bucket terlihat dari dua host akun sama | Satu meter dengan dua referensi tampilan |

Untuk config v2, ubah ID tab lama di daftar urutan dan daftar tersembunyi. Pertahankan posisi pertama bila ada duplikasi. Pertahankan identitas settings Claude dan preferensi pengguna. Bedakan `agents.enabled` dari status koneksi. Default provider baru dan pencarian lirik daring mati. Nilai durasi kartu di luar rentang kembali ke bawaan. Hormati animasi Windows saat dimatikan.

## 1. Limit Claude

Contoh satu baris stream yang diformat ulang untuk dibaca. Cari `usage_report` pada event `assistant`, terpisah dari konten teks. Jangan menganggap setiap respons memiliki field ini.

```json
{
  "type": "assistant",
  "usage_report": {
    "rate_limits": {
      "limits": [
        {"kind":"session","group":"session","percent":62,"resets_at":"2026-12-27T05:30:00Z","is_active":true},
        {"kind":"weekly_all","group":"weekly","percent":41,"resets_at":"2026-12-29T00:00:00Z"},
        {"kind":"weekly_scoped","percent":12,"scope":{"model":{"display_name":"Demo"}},"resets_at":null}
      ]
    }
  }
}
```

Cadangan status line yang sudah dipangkas ke field relevan.

```json
{
  "rate_limits": {
    "five_hour": {"used_percentage": 62, "resets_at": 1798349400},
    "seven_day": {"used_percentage": 41, "resets_at": 1798502400}
  }
}
```

| Sumber | Kunci internal | Waktu |
| --- | --- | --- |
| `session` atau `five_hour` | `five_hour` | ISO 8601 berzona dari laporan, detik Unix dari status line |
| `weekly_all` atau `seven_day` | `weekly_all` | Sama |
| `weekly_scoped` | Jenis dan label scope model atau surface | Biarkan kosong jika sumber tidak mengirim |
| Jenis lain | Tidak ditampilkan sebagai meter yang dikenal | Hitung kejadian anonim saja |

- Normalisasikan per meter menjadi jenis, scope, persen desimal 0–100, waktu reset opsional, waktu observasi UTC, sumber dan generasi lokal. Gunakan `kind` untuk klasifikasi. Label sumber hanya untuk tampilan. `is_active` tidak mengganti pilihan manual pengguna.
- Simpan angka presisi sumber untuk ambang. Usulan tampilan ringkas membulatkan ke bawah agar 89,9% tidak tampak sebagai 90% kritis. Hitung sisa tampilan dari 100 dikurangi angka ringkas agar konsisten.
- JSON rusak, bukan angka, nilai di luar rentang atau waktu tanpa zona tidak menghasilkan observasi valid untuk field tersebut. Satu meter gagal tidak membatalkan meter lain. Bedakan laporan hilang, `null` dan daftar kosong.
- Gabung per jendela yang sama. Jangan menjumlahkan dua sumber. Tolak generasi usang. Jangan memadukan akun berbeda. Jika konteks sumber berganti, kosongkan cache aktif sebelum menerima data baru. Jika kesesuaian akun belum dipastikan, pilih satu sumber.
- Usia sampai 15 menit normal, lebih dari 15 menit sampai 6 jam redup, lebih dari 6 jam kosong. Setelah reset lewat, usulan tampilan `checking…` mengalahkan cache lama. Jangan mengumumkan pemulihan dari jam lokal saja. Tanpa reset, tampilkan persen valid tanpa countdown.
- Kunci deduplikasi kabar memakai jenis, scope, reset dan ambang. Jika reset belum diketahui, tahan status selama observasi beruntun. Jangan membunyikan kabar pada setiap refresh. Tampilkan reset lokal dengan zona waktu saat ini.

**Contoh deterministik.** Pada 27 Desember 2026 pukul 11.00 WIB, fixture laporan menunjukkan `5h 62%`, sisa waktu 1 jam 30 menit dan reset mingguan Selasa pukul 07.00 WIB. Jika sumber tidak mengirim meter mingguan lagi, umur meter mingguan tetap berjalan.

## 2. Hook pengamatan

Satu pesan event JSON UTF-8 diakhiri LF. Nama pipe memisahkan pengguna, sesi Windows dan profil Claude. Pipe menolak klien jarak jauh. Jangan mengirim objek hook asli. Kanal cadangan berawalan `limits-v1:` hanya menerima satu atau dua meter 5 jam/mingguan yang sudah disaring, bukan isi status line.

```json
{"v":1,"at":123456789,"event":"PermissionRequest","session_id":"demo-01","project":"sample","tool":"Bash","entrypoint":"unknown"}
```

| Field | Aturan |
| --- | --- |
| `v`, `at` | Versi skema 1; untuk hook Claude, `at` adalah counter QPC mentah yang monoton pada mesin dan boot yang sama. Bukan Unix time; hanya untuk urutan event, bukan durasi UI |
| `session_id`, `event` | Wajib ada dan tidak kosong. Event berasal dari `hook_event_name` |
| `entrypoint` | Hanya `unknown` sampai penanda host terverifikasi |
| `project` | Nama folder terakhir yang lolos validasi, tanpa path. Tersembunyi di UI secara bawaan. Tidak masuk log. Pembaca transkrip tidak menggunakan path dari hook |
| `agent_id`, `tool`, `notification_type` | Opsional. `tool` berasal dari `tool_name`. Pisahkan subagent dari induk |
| `failure` | Hanya kategori kesalahan pada `StopFailure`. Jangan masukkan argumen atau pesan kesalahan mentah |

**Usulan batas** maksimal 16 KiB per pesan yang sudah dipilih. Bila pesan melampaui batas, kirim metadata minimum yang valid atau abaikan. Jangan memotong JSON di tengah byte. Abaikan versi yang belum dikenali. Helper pasif tetap keluar 0 tanpa output pada kegagalan.

### Urutan yang harus diuji

| Rangkaian | Hasil |
| --- | --- |
| UserPromptSubmit → PreToolUse → PostToolUse | Working dengan waktu awal yang sama |
| PermissionRequest → Notification permission_prompt | Satu pemberitahuan tertunda per permintaan yang dapat dikenali |
| PreToolUse AskUserQuestion → PostToolUse | Waiting lalu Working. Tidak pernah menawarkan Allow untuk pertanyaan |
| Stop → SessionEnd → event lama | Done lalu dihapus. Event lama tidak menghidupkan kembali sesi |
| StopFailure → UserPromptSubmit | Failed lalu Working dengan durasi baru |
| Interrupt → Notification idle_prompt | Idle tetap Idle |
| PermissionRequest dengan `agent_id` → event induk | Waiting pada kartu induk sampai agen yang sama melanjutkan alat, mengirim SubagentStop, atau giliran induk dibatalkan maupun diganti |
| Interrupt atau prompt baru → permintaan subagent terlambat | Abaikan jika counter helper lebih lama dari batas giliran. Aktivitas alat induk dalam giliran yang sama bukan batas baru |
| Working tanpa event 30 menit | Idle. Jangan menerapkan timeout ini sebagai persetujuan untuk Waiting |

Gunakan nomor urut penerima dan penanda giliran jika ada. `PermissionRequest` tidak menjamin `tool_use_id`. Jangan menggabungkan dua permintaan hanya karena nama alat sama. Jika hasil tidak dapat dikorelasikan, tampilkan `Review in Claude`. Pemberitahuan tidak membuktikan izin disetujui atau ditolak.

## 3. JSONL dan biaya

```json
{"type":"assistant","timestamp":"2026-12-27T04:00:00Z","message":{"id":"msg-demo","model":"demo","usage":{"input_tokens":20,"output_tokens":4}}}
```

Simpan offset byte, identitas file dan sisa baris yang belum lengkap. Saat membaca ulang ID yang sama, kurangi kontribusi sebelumnya sebelum menambah baris terakhir. Jika output pada contoh berubah dari 4 menjadi 9, total menjadi 29 token. Pertahankan satu kontribusi saat pesan muncul di log induk dan subagent. Abaikan model sintetis. Saat file diganti atau dipangkas, bangun ulang indeks yang terpengaruh.

Hitung Today dari tengah malam lokal dan hitung ulang saat zona waktu berubah. Labeli agregasi 5 jam sebagai estimasi aktivitas lokal. Rentang dimulai pada reset dikurangi lima jam jika reset valid. Token lokal tidak boleh menentukan persentase paket. Harga dihitung per kategori sesuai unit tabel bertanggal. Jangan menghitung total cache write sekaligus dengan rincian 5 menit dan 1 jam. Jika harga hilang seluruhnya, tampilkan `—`. Jika hanya sebagian diketahui, tampilkan estimasi parsial dengan `+`.

## 4. Konfigurasi

Validasi tipe, versi dan rentang sebelum menerapkan snapshot. Pertahankan kunci tidak dikenal. Usulan batas mengikuti PRD, yaitu scale 100–150%, offset 0–120 DIP, Shelf 1–30, ambang 1–100 unik dan terurut, tab unik dan dikenal. Versi konfigurasi yang lebih baru dibuka tanpa menulis ulang. Jangan menimpa arsip konfigurasi rusak sebelumnya.

Connect dan Disconnect bekerja pada dokumen JSON di memori lebih dulu. Gunakan salinan asli untuk pemulihan, cek perubahan sebelum penggantian atomik, verifikasi hasil dan pertahankan modifikasi pihak lain. Bila ada konflik, batalkan penulisan dan muat ulang. Jangan mengembalikan seluruh backup lama di atas perubahan pengguna. Status line lama hanya boleh diteruskan bila semantik perintah dan keluaran dapat dipertahankan. Jika belum, biarkan pengaturan lama tetap bekerja.

## Fixture tinjauan

[scenarios.json](../fixtures/scenarios.json) menyatakan harapan produk setelah normalisasi. Nama event dan alias di sana sengaja bebas dari format masing-masing host. Gunakan sebagai kasus uji deterministik dengan jam virtual. Jangan kirim langsung ke pipe atau CLI.
