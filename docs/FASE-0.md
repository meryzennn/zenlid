# Fase 0 · Pembuktian di Windows 11

[Beranda](../README.md) · [Kriteria uji](PENGUJIAN.md) · [Isi hasil di sini](temuan.md)

**Tujuan** menentukan apakah Zenlid bisa membaca kuota dan status sesi secara aman sambil menjaga notch tetap ringan. Seluruh perintah di sini adalah panduan untuk mesin uji Windows. Implementasi uji Fase 0 ada di workspace; status dan bukti aktual dicatat di [temuan](temuan.md).

## P0-01 · Workspace dan pemeriksaan awal

Gunakan Windows 11 x64, Rust stable dengan toolchain MSVC, Visual Studio Build Tools dengan workload Desktop development with C++, Windows SDK dan Git. Catat versi dengan PowerShell.

```powershell
rustup show active-toolchain
rustc -Vv
cargo -V
git --version
Get-Command claude.exe -CommandType Application -ErrorAction SilentlyContinue
```

Jika komponen belum ada, ikuti [panduan Windows untuk Rust](https://learn.microsoft.com/en-us/windows/dev-environment/rust/setup). CLI Claude tidak dibutuhkan untuk membangun UI contoh.

1. Siapkan virtual workspace Cargo di root, folder `crates`, `fixtures` dan workflow `.github/workflows/ci.yml`. Jadikan `zenlid-core` library serta `zenlid-app` dan `zenlid-hook` binary. Target binary app bernama `zenlid`. Tunda `zenlid-settings` sampai pemilihan toolkit v0.1.
2. Terapkan profil release PRD bagian 12. Commit `Cargo.lock` untuk workspace aplikasi setelah dependency resolution berhasil. Abaikan `target/`, log, cache, konfigurasi lokal, dan materi uji mentah.
3. CI berjalan pada `windows-latest` untuk push dan pull request, akses minimum `contents: read`. Gunakan checkout dan toolchain yang ditinjau, format, lint, tes fixture dan build release. Jangan memasukkan akun Claude, memicu sesi nyata, atau menganggap runner mewakili desktop 165 Hz.
4. Jalankan [empat pemeriksaan repo](../AGENTS.md) dari root. Periksa nama binary di `target\x86_64-pc-windows-msvc\release`. Simpan status masing-masing pemeriksaan.

**Lulus** ketika build dan tes berjalan lokal di Windows dan CI Windows. Core bebas dari impor platform. Jika repo remote belum ada, tandai CI tertunda dan lanjutkan pembuktian independen.

## P0-02 · Uji sumber limit satu kali

### Pisahkan profil

Buka sesi PowerShell baru untuk pengujian. Blok berikut membuat dua folder baru dengan identitas acak. Folder konfigurasi hanya dipakai untuk uji. Folder kerja probe harus kosong. Jangan memakai `Zenlid\probe`, karena aplikasi menolak membaca limit jika folder itu berisi sesuatu. Tidak ada perubahan variabel permanen.

```powershell
$runId = [guid]::NewGuid().ToString('N')
$root = Join-Path $env:LOCALAPPDATA "Zenlid\test\$runId"
$config = Join-Path $root 'claude'
$probe = Join-Path $root 'probe'
New-Item -ItemType Directory -Path $config, $probe -ErrorAction Stop | Out-Null
$env:CLAUDE_CONFIG_DIR = $config
$cli = (Get-Command claude.exe -CommandType Application -ErrorAction Stop |
    Select-Object -First 1).Source
& $cli --version
```

Jika CLI tidak ditemukan, catat `cli_missing`. Jika profil uji belum login, pengguna dapat masuk melalui alur resmi CLI di profil itu. Jangan menyalin konfigurasi akun atau kredensial dari profil utama. Pastikan hak akses dan metode masuk sesuai tujuan pengujian. Jangan mengasumsikan isolasi file menjamin isolasi seluruh sesi login sistem.

### Probe dan bukti

1. Periksa dukungan flag dengan `& $cli --help`. Catat versi CLI, jenis paket secara umum, jam lokal dan zona waktu. Buka `/usage` interaktif di profil uji dan catat hanya persen serta reset. Hentikan aktivitas lain pada akun selama pengamatan bila memungkinkan.
2. Jalankan satu kali dari folder kosong. Blok di bawah hanya menampilkan jenis meter yang dikenal, persentase, reset dan status proses. Jangan aktifkan transkripsi PowerShell, pengalihan stream mentah ke file atau logging verbose tambahan. Hentikan manual dengan Ctrl+C jika melewati 30 detik. Implementasi Rust harus menegakkan timeout sendiri.

```powershell
$previousProbe = $env:ZENLID_PROBE
Push-Location -LiteralPath $probe -ErrorAction Stop
try {
    $env:ZENLID_PROBE = '1'
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $seen = $false
    & $cli -p '/usage' --output-format stream-json --verbose --safe-mode --no-session-persistence 2>$null |
        ForEach-Object {
            try { $item = $_ | ConvertFrom-Json -ErrorAction Stop } catch { return }
            if ($item.type -eq 'assistant' -and $null -ne $item.usage_report) {
                $seen = $true
                $rows = $item.usage_report.rate_limits.limits
                if ($null -eq $rows) { 'meters unavailable' }
                else {
                    foreach ($row in $rows) {
                        if ($row.kind -in @('session','weekly_all','weekly_scoped')) {
                            [PSCustomObject]@{
                                Kind = $row.kind
                                Used = $row.percent
                                Reset = $row.resets_at
                            }
                        }
                    }
                }
            }
        }
    $exitCode = $LASTEXITCODE
    $watch.Stop()
    [PSCustomObject]@{ Report = $seen; ExitCode = $exitCode; Ms = $watch.ElapsedMilliseconds }
} finally {
    $env:ZENLID_PROBE = $previousProbe
    Pop-Location
    Remove-Variable item, rows, row -ErrorAction SilentlyContinue
}
```

3. Bandingkan angka pada jendela dan zona waktu yang sama sebelum memeriksa pembulatan. Jika hanya ada teks, jangan merekam isinya. Klasifikasikan hasil sesuai tabel berikut.
4. Catat durasi proses dan puncak memori CLI secara terpisah dari Zenlid. Periksa apakah ada indikasi respons model, penggunaan token atau biaya. Bila ada atau hasilnya ambigu, hentikan pengulangan dan laporkan.
5. Hanya bila probe pertama berhasil dan pemilik menyetujui uji berulang, lakukan pengamatan hingga **20 kali total**. Catat jumlah percobaan sebenarnya, perubahan limit, median dan nilai terburuk durasi. Jika meter dibulatkan, tulis “tidak ada perubahan yang terlihat pada resolusi meter”. Hindari simpulan biaya nol.

| Hasil | Langkah berikutnya |
| --- | --- |
| `session` dan `weekly_all` valid | Bandingkan dengan CLI interaktif dan Desktop untuk akun yang sama |
| Hanya satu jendela | Tampilkan sebagian. Periksa apakah sumber pembanding memang menyediakan jendela lain |
| `usage_report` hilang | Cek versi, mode login, paket dan dukungan flag. Jangan mengganti login otomatis |
| `rate_limits` atau `limits` null | Data tidak tersedia. Jangan isi nol |
| `limits` kosong | Tidak ada meter yang dilaporkan. Bedakan dari JSON rusak |
| CLI tidak ada, offline atau timeout | Simulasikan UI terdegradasi. Tidak ada loop retry dalam Fase 0 |

**Pemeriksaan tanpa akun.** `rtk proxy powershell -NoProfile -ExecutionPolicy Bypass -File tools\Test-UsageReport.ps1 -SelfTest` hanya menggunakan data sintetis, tanpa memulai Claude. `meters_reported` berarti kedua meter utama valid; `meters_partial` berarti ada pembacaan valid tetapi salah satu atau kedua meter utama tidak tersedia. `no_known_meters` menandai jenis baru saja, `invalid_meters` menandai daftar tanpa pembacaan valid yang berisi entri rusak. `invalid_report` membedakan format rusak dari `report_missing`, `meters_unavailable` dan `no_meters`. Periksa juga `invalidLines`, `invalidMeters` dan `unknownMeters` bila sebagian data berhasil terbaca.

**Jalur cadangan.** Hanya di profil uji dan dengan persetujuan, amati `rate_limits` dari status line setelah respons API pertama pada sesi yang memang sedang dipakai. Uji jendela yang tidak ada. Jika hanya jalur ini yang berhasil, laporkan keterbatasan untuk pengguna Desktop saja dan minta keputusan sebelum mengubah sumber utama.

## P0-03 · Hook pasif dan dua host

Bangun helper minimal dan penerima lokal sesuai [kontrak data](KONTRAK-DATA.md). Mulai dengan fixture sintetis. Uji pipe hilang, sibuk, payload rusak, helper ganda, event probe dan penutupan app. Pastikan stdout dan stderr kosong, exit 0 serta latensi tercatat.

Contoh konfigurasi lengkap minimal **hanya untuk profil uji baru** setelah executable tersedia. Ganti lokasi contoh dengan path absolut hasil build. Jangan menimpa file konfigurasi berisi pengaturan lain.

```json
{
  "hooks": {
    "PermissionRequest": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "C:/zenlid/target/x86_64-pc-windows-msvc/release/zenlid-hook.exe",
            "args": ["event"],
            "timeout": 5
          }
        ]
      }
    ]
  }
}
```

1. Mulai sesi interaktif baru pada direktori demo kosong. Verifikasi hook dikenali host. Tambahkan grup dengan pola sama untuk `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop` dan `SessionEnd` yang didukung. Uji event lain dari PRD dengan fixture dahulu.
2. Gunakan tugas demo sederhana yang menyentuh file uji, misalnya membuat `demo.txt` di direktori demo. Pertahankan kebijakan izin normal. Jika host tidak meminta izin, catat kondisi tersebut. Jangan memaksa melalui perubahan kebijakan global.
3. Uji Desktop lokal terpisah. Ikuti [petunjuk Desktop](https://code.claude.com/docs/en/desktop) tentang `CLAUDE_CONFIG_DIR`, keluar sepenuhnya dan buka kembali. Jangan mengandalkan variabel dari terminal lain. Jika tidak dapat membuktikan profil uji aktif, gunakan profil Windows uji yang terisolasi atau tandai blokir.
4. Jalankan dua sesi bersamaan, jawab melalui host asli dan cocokkan urutan status per sesi. Tidak boleh ada tombol Allow atau Deny di Zenlid. Bedakan asal yang diatur penguji dari asal yang terdeteksi otomatis.
5. Catat hanya kategori event, waktu relatif, ID pengganti dan hasil. Periksa format JSONL pada proyek demo, termasuk baris duplikat dan subagent bila ada. Buat ulang fixture dari field yang diizinkan. Jangan menyalin berkas sumber.
6. Sesudah uji, tutup sesi, lepas hanya entri uji, pulihkan pengaturan lingkungan Desktop yang diubah untuk pengujian, kemudian tutup PowerShell uji. Pertahankan profil uji sampai proses aktif berhenti. Jangan menghapus folder Claude milik pengguna.

## P0-04 dan P0-05 · Bentuk dan gerak

Bangun notch dari [spesifikasi UX](UX.md) dengan tiga keadaan terlihat dan data sintetis. Gunakan input pengujian lokal untuk memicu kabar serta event selesai. Uji hover, klik, perubahan target saat bergerak, klik di sudut transparan, skala 100/125/150%, animasi Windows mati dan dua monitor dengan laju berbeda. Pisahkan gambar cincin 30 fps dari transisi bentuk dan kartu yang adaptif, maksimum 75 fps. Catat fokus dan frame time mengikuti [rencana uji](PENGUJIAN.md).

Untuk klik tembus manual, jalankan `powershell -NoProfile -ExecutionPolicy Bypass -File tools\Test-NotchClickThrough.ps1` setelah build release tersedia. Harness menunggu sampai notch terlihat. Classifier dapat menyembunyikannya saat jendela tanpa caption menutupi monitor utama; kondisi itu tidak membuktikan fullscreen. Tekan Ctrl+C untuk membatalkan. Klik marker `LC`, `BL`, `BC`, `BR`, dan `RC` dengan mouse fisik; penghitung berubah hanya bila jendela di bawah notch menerima klik. Tekan `Finish` untuk menutup probe dan preview. Hasil harness tidak menguji pertukaran monitor atau DPI lain; catat versi, skala dan hasil aktual di [temuan](temuan.md).

## P0-06 · Ukur dan ambil keputusan

Gunakan release build tanpa debugger. Ukur idle tertutup selama satu jam dengan data statis dan ulangi dengan penerima hook pasif. Pisahkan proses anak. Isi tabel bukti dan keputusan di [temuan](temuan.md). Jika satu syarat belum terbukti, laporkan syarat itu sebagai tertunda. Lanjutkan pembuktian independen dan pengembangan A1–A7 sesuai [K21](KEPUTUSAN.md). Hasil sintetis tidak menggantikan bukti nyata.

## Eksperimen tambahan 1.5 setelah pengembangan diizinkan

P0-02 dan P0-03 di atas khusus Claude. Ikuti [urutan validasi agen](RISET-AGEN.md) beserta X01–X12 dalam [pengujian](PENGUJIAN.md). Mulai dari data sintetis. Uji satu host setiap kali sebelum menguji sesi bersamaan. Tidak ada konfigurasi lintas host yang boleh diasumsikan kompatibel. Jangan jalankan probe akun untuk menyelesaikan tugas riset dokumen.

## Penajaman P0-06 untuk 1.6

Jalankan B01 dan O01 dengan cakupan proses terpisah sesuai [PERFORMA.md](PERFORMA.md). Tinjau [skenario sintetis](../fixtures/scenarios.json) untuk mengukur dampak rotasi. Tandai O02–O06 tertunda bila modul belum tersedia.
