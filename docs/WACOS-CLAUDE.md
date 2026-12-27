# Cara WacOS membaca Claude dan pilihan untuk Zenlid

[PRD](../PRD-Zenlid.md) · [Agen lain](RISET-AGEN.md) · [Performa](PERFORMA.md)

**Kesimpulan untuk Zenlid** — pisahkan pertanyaan “sedang bekerja?”, “berapa token lokal?” dan “berapa batas akun?”. WacOS memperoleh sinyal dari file yang ditulis Claude Code lokal. Dengan cara ini, pekerjaan dari tab Code di aplikasi desktop bisa terpantau bila menghasilkan data lokal yang cocok. Ini tidak menjamin akses ke percakapan biasa Claude Desktop.

## Bagian yang bisa diperiksa

Pembacaan sumber publik pada [revisi a3b23a4](https://github.com/renzyxreal/WacOS/blob/a3b23a4c0bf41bf5ab3d21323777216c496dc336/rust-teste/shell/src/ilha_claude.rs) dibatasi pada modul Claude untuk notch. Mekanisme dapat berubah pada versi lain. Tidak ada kode atau aset WacOS yang disertakan.

| Pertanyaan | Temuan dari modul | Dampak untuk Zenlid |
| --- | --- | --- |
| Di mana sumber data? | [Baris 188–191](https://github.com/renzyxreal/WacOS/blob/a3b23a4c0bf41bf5ab3d21323777216c496dc336/rust-teste/shell/src/ilha_claude.rs#L188-L191) memilih `CLAUDE_CONFIG_DIR` jika diatur, atau `%USERPROFILE%\.claude` | Pastikan profil lokal yang dipilih pengguna. Jangan menganggap semua host berbagi profil |
| Bagaimana tahu sesi bekerja? | [Baris 266–310](https://github.com/renzyxreal/WacOS/blob/a3b23a4c0bf41bf5ab3d21323777216c496dc336/rust-teste/shell/src/ilha_claude.rs#L266-L310) memeriksa `sessions\<pid>.json`, status `busy` dan proses yang masih hidup | File dan PID saja tidak membuktikan asal Desktop, permintaan izin, atau kuota |
| Bagaimana jumlah token didapat? | [Baris 313–436](https://github.com/renzyxreal/WacOS/blob/a3b23a4c0bf41bf5ab3d21323777216c496dc336/rust-teste/shell/src/ilha_claude.rs#L313-L436) membaca log proyek JSONL secara bertahap dan menangani pesan berulang | Jumlah lokal bisa tidak lengkap. Biaya setara API hanya estimasi |
| Seberapa sering diperbarui? | [Worker](https://github.com/renzyxreal/WacOS/blob/a3b23a4c0bf41bf5ab3d21323777216c496dc336/rust-teste/shell/src/ilha_claude.rs#L148-L178) tidur sekitar 1,5 detik saat aktif dan 4 detik ketika diam. [Langkah pembaruan](https://github.com/renzyxreal/WacOS/blob/a3b23a4c0bf41bf5ab3d21323777216c496dc336/rust-teste/shell/src/ilha_claude.rs#L437-L505) memeriksa interval 15 detik untuk penelusuran file | Polling itu tidak menjamin kabar izin di bawah satu detik. Angka interval tidak bisa dikonversi langsung ke persentase CPU |
| Apakah ada kuota resmi? | [Baris 526–550](https://github.com/renzyxreal/WacOS/blob/a3b23a4c0bf41bf5ab3d21323777216c496dc336/rust-teste/shell/src/ilha_claude.rs#L526-L550) memeriksa cache opsional `token-optimizer\rate-limits.json` yang masih segar, sekitar 15 menit, untuk batas 5 jam | Cache alat tambahan mungkin kosong saat hanya memakai Desktop. Jangan mengubah jumlah token 5 jam menjadi persen langganan |

## Usulan urutan data Zenlid

1. **Peristiwa utama.** Uji [hook Claude Code](https://code.claude.com/docs/en/hooks) pada CLI Windows, lalu [Desktop Code lokal](https://code.claude.com/docs/en/desktop) secara terpisah. Ambil nama event, ID sesi, waktu dan jenis alat yang dibutuhkan. Lewatkan hanya atribut aman. Mode pasif tidak menulis keputusan. `PermissionRequest` memicu perhatian. `busy` saja tidak cukup.
2. **Pemulihan bila mulai terlambat.** Uji [Agent View](https://code.claude.com/docs/en/agent-view) melalui `claude agents --json --all` pada build yang mendukungnya saat startup atau kehilangan event. Periksa cakupan yang benar-benar terlihat. Cocokkan ID dan konteks sesi, cek usia snapshot, jangan memulai CLI setiap detik. `waiting` bisa meminta input selain izin. Tampilkan `Needs you` bila jenis permintaan belum pasti. Jangan menyimpulkan bahwa setiap sesi Desktop tercakup.
3. **Fallback file lokal opsional.** Hanya jika pengguna memilihnya dan format teruji. Pantau direktori terbatas, debounce perubahan, baca tambahan data sejak offset terakhir, tangani rotasi dan truncation. Bila [ReadDirectoryChangesW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-readdirectorychangesw) kehilangan perubahan akibat overflow, sinkronkan ulang daftar file terbatas. Jangan membaca ulang seluruh riwayat tiap frame. Abaikan teks percakapan dan jangan menulis isi mentah ke log.
4. **Kuota independen.** Uji ketersediaan laporan terstruktur dan [status line](https://code.claude.com/docs/en/statusline) yang diaktifkan pengguna. Tampilkan persentase hanya jika jenis meter, akun, satuan dan umur data diketahui. Tanpa itu, tetap tampilkan sesi dan durasi. Jangan bergantung pada file cache alat pihak lain.

## Matriks pembuktian Desktop

| Kondisi | Yang harus dibuktikan | Jika tak tersedia |
| --- | --- | --- |
| Hanya Desktop Code lokal, terminal ditutup | Event mulai dan akhir, ID stabil, waktu notifikasi, apakah snapshot melihat sesi | `Not connected` untuk host tanpa bukti |
| Desktop dan CLI mengerjakan dua folder | Dua ID induk dan urutan event, satu meter per konteks akun | Gunakan label `Local` bila asal tidak diketahui |
| Sesi sama dikembalikan dari dua jalur | Profil dan ID cocok, satu kartu serta satu notifikasi | Jangan menyatukan hanya karena judul sama |
| Claude chat biasa atau tugas jauh | Tidak membuat kartu Code dari nama proses | Jelaskan batas lingkungan di Settings |
| Izin muncul lalu dibatalkan di host | Kabar muncul sekali, berhenti saat ada bukti pembatalan | Jika sinyal putus, kembalikan ke `Check host` |
| Aplikasi ditutup saat agen masih berjalan | Pemulihan hanya untuk sesi yang masih terkonfirmasi | Tahan keputusan dan angka yang usang |

Semua baris masih memerlukan uji Windows. Lakukan pada profil uji terpisah. Bandingkan keluaran yang telah disamarkan, versi host dan biaya proses tambahan di [temuan](temuan.md).
