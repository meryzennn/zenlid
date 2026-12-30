# Arsitektur Rust dan Win32

[Beranda](../README.md) · [PRD bagian 8](../PRD-Zenlid.md) · [Kontrak data](KONTRAK-DATA.md)

Arsitektur target memisahkan data dari gambar. Pada Fase 0, renderer menerima contoh yang dapat diputar ulang sehingga kegagalan CLI tidak menghalangi pengukuran gambar.

## Perluasan untuk beberapa agen

Pertahankan satu UI thread dan satu pemilik antrean. Pisahkan adapter host, normalisasi peristiwa, penyimpanan sesi induk, pemilihan kartu dan transform visual. Perlakukan pembaca kuota sebagai sumber independen. Diagram berikutnya memperlihatkan jalur awal Claude. Sumber baru masuk antrean yang sama sesudah normalisasi. Tidak ada proses berat per kartu.

[Kontrak lintas host](RISET-AGEN.md) mendefinisikan identitas tiap lapisan. [Transisi](ANIMASI-KARTU.md) memerlukan paling banyak tiga bidang kartu dan satu visual sementara. [Media](MUSIK-DAN-LIRIK.md) memiliki nomor generasi sendiri agar pergantian agen tidak mereset audio. Jangan menyalurkan metadata lagu kepada agen.

## Batas proses

| Komponen | Tanggung jawab | Batas |
| --- | --- | --- |
| `zenlid-core` | Reduksi event, waktu, seleksi data, layout logis, spring | Tanpa Win32, I/O, jam sistem implisit, atau ketergantungan UI |
| `zenlid-app` → `zenlid.exe` | Window, DirectComposition, Direct2D, DirectWrite, worker dan penyimpanan | Satu pemilik state UI. Tidak menunggu CLI, jaringan atau file besar pada thread UI |
| `zenlid-hook.exe` | Pilih field stdin, kirim ke pipe, segera keluar | Mode pasif tidak menyimpan payload. Output netral sesuai host dan jenis event |
| `zenlid-settings.exe` | Validasi dan pembaruan konfigurasi per pengguna mulai v0.1 | Proses terpisah yang boleh menerima fokus setelah dibuka pengguna |
| `zenlid-setup.exe` → `Zenlid-Setup.exe`, `uninstall.exe` | Pasang, perbarui dan copot untuk satu pengguna (K51) | Tanpa hak admin. Berkas ikut di ujung exe. Semua berkas diganti bersama atau dikembalikan. Notch hanya menjalankannya setelah hash cocok |

```mermaid
flowchart TD
    CLI["CLI /usage"] --> Probe["Worker limit"]
    Host["Claude Code lokal"] --> Hook["Helper pasif"]
    Hook --> Pipe["Penerima pipe"]
    Windows["Media dan audio Windows"] --> Media["Worker media"]
    Probe --> Queue["Antrean event"]
    Pipe --> Queue
    Media --> Queue
    Demo["Fixture Fase 0"] --> Queue
    Queue --> Reduce["State di thread UI"]
    Reduce --> Layout["Layout dalam DIP"]
    Layout --> Scene["Gambar dan komposisi"]
    Layout --> Region["Region untuk klik"]
```

## Siklus hidup

1. Terapkan DPI awareness Per-Monitor V2 sebelum membuat window. Ambil mutex per pengguna. Instance kedua meminta instance utama membuka panel dan keluar. Uji pemulihan setelah proses lama mati.
2. Baca konfigurasi kecil dan cache yang valid. Bila rusak, tampilkan state bawaan. Bentuk frame pertama tanpa menunggu jaringan atau CLI.
3. Buat popup tanpa bingkai dengan `WS_EX_TOPMOST`, `WS_EX_TOOLWINDOW`, `WS_EX_NOACTIVATE`, `WS_EX_NOREDIRECTIONBITMAP`. Tampilkan tanpa aktivasi. Gunakan `SWP_NOACTIVATE` ketika mengubah posisi. Uji `WM_MOUSEACTIVATE` dengan `MA_NOACTIVATE` agar klik tetap diproses.
4. Hubungkan surface komposisi, jadwalkan hanya worker yang aktif, lalu tunggu pesan atau deadline terdekat. Saat shutdown, batalkan operasi, lepas handle dan callback, lalu bebaskan resource GPU pada thread pemiliknya. Shutdown tidak boleh menghasilkan keputusan izin.

## Jalur gambar

- Gunakan perangkat D3D11 dengan dukungan BGRA. Bangun device Direct2D dari DXGI dan target DirectComposition pada HWND. Uji swap chain komposisi dua buffer dengan format `B8G8R8A8_UNORM`, alpha premultiplied, `FLIP_SEQUENTIAL` dan `STRETCH`. Perlakukan sebagai baseline pengukuran.
- Hitung satu snapshot geometri dalam DIP. Turunkan koordinat piksel untuk render dan region dari snapshot yang sama. Pertimbangkan buffer cukup untuk batas panel selama transisi agar tidak mengalokasikan ulang setiap frame. Ukur RAM dan clipping sebelum menetapkan strategi.
- Clear transparan, gambar bentuk dan teks, present serta commit perubahan visual yang perlu. Pisahkan visual cincin agar putaran 30 fps tidak menggambar ulang seluruh panel. Cache text layout berdasarkan teks, font, lebar dan DPI. Batasi cache sampul.
- Gunakan region sesuai siluet aktual. Setelah `SetWindowRgn` sukses, sistem memiliki region itu. Jika gagal, lepaskan handle yang masih dimiliki aplikasi. Terapkan hanya bila geometri piksel berubah. Uji click-through ke proses lain secara nyata, termasuk saat transisi.
- Ketika DPI atau monitor berubah, batalkan tracking pointer lama, hitung anchor baru, buat ulang resource sesuai skala, pasang region dan present frame baru. Saat device hilang, hentikan present, buat ulang resource dan pertahankan state logis. Hindari retry tanpa jeda.

## Waktu dan perubahan target

Untuk satu dimensi dengan target tetap selama satu langkah, pakai pendekatan eksak pegas teredam di bawah redaman kritis. Konvensi response perlu dikunci agar pengujian konsisten. Gunakan detik dan kecepatan DIP per detik.

```text
w = 2π / 0.38
a = 0.82 * w
b = w * sqrt(1 - 0.82²)
d = x - target
q = (v + a*d) / b
e = exp(-a*dt)
c = cos(b*dt)
s = sin(b*dt)
x_next = target + e * (d*c + q*s)
v_next = e * (v*c - (a*q + b*d)*s)
```

Ketika target berubah di tengah animasi, evaluasi sampai waktu perubahan dengan target lama, pertahankan posisi dan kecepatan, lalu ganti target. Gunakan waktu monoton. Untuk durasi kalender dan reset simpan waktu absolut. Setelah resume, hitung ulang deadline tanpa memainkan ulang seluruh frame.

**Usulan uji** hentikan animasi bila selisih tiap dimensi < 0,1 DIP dan kecepatan < 0,5 DIP/detik. Tetapkan posisi tepat pada target dan nolkan kecepatan. Uji nilai pada 60, 100 dan 165 Hz menggunakan waktu total identik.

## Antrean dan pekerjaan latar belakang

| Sumber | Prioritas dan strategi | Perilaku ketika sumber berhenti |
| --- | --- | --- |
| Izin, Stop, SessionEnd | Urut per sesi. Pisahkan dari sampel visual yang boleh digabung | Jangan mengirim keputusan. Host tetap memegang kendali |
| Kuota | Satu probe aktif. Gabungkan pemicu dan beri nomor generasi | Cache sesuai usia. Hasil lama tidak menimpa generasi baru |
| Level suara dan posisi | Simpan sampel terakhir yang relevan | Hentikan animasi dan kembali ke fallback |
| System | Maksimal satu pengambilan tiap detik saat halaman tampak | Batalkan jadwal ketika halaman ditutup |
| Konfigurasi | Baca di worker, validasi sebelum menerapkan snapshot | Pertahankan snapshot valid terakhir saat penulisan berlangsung |

Gunakan antrean berbatas dengan penghitung overflow anonim. Saat penuh, buang sampel visual lama lebih dahulu. Penerima hook tidak boleh menunggu kapasitas UI tanpa batas. Jika status mungkin tidak lengkap, minta pengguna memeriksa host.

## Rencana pembanding

Jika private working set melewati anggaran, ukur terpisah kondisi window kosong, surface, teks, cincin, worker dan cache. Bandingkan baseline dengan Direct2D software dan `UpdateLayeredWindow` memakai ukuran, skala dan durasi sama. Pertahankan renderer native dan laporkan selisih terhadap [sasaran optimasi](PERFORMA.md). Tidak ada perubahan stack otomatis.
