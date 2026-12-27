# Referensi teknis

[Beranda](../README.md) · [Keputusan](KEPUTUSAN.md)

Pemeriksaan dokumentasi untuk draf 27 Desember 2026. Halaman daring dapat berubah. Catat versi yang terpasang saat menjalankan eksperimen.

## Referensi visual

- [README WacOS](https://github.com/renzyxreal/WacOS) menyebut Dynamic Island opsional dalam proyek shell yang lebih luas. Zenlid membatasi lingkup pada notch.
- [Lisensi WacOS](https://github.com/renzyxreal/WacOS/blob/main/LICENSE) membatasi penggunaan ulang. Tulis implementasi dan aset sendiri. Analisis modul Claude dipisahkan dari tinjauan visual.
- Screenshot kiriman pengguna dipakai sebagai acuan penempatan informasi. Paket ini tidak membundel aset dari aplikasi referensi.

## Claude Code

| Rujukan | Informasi yang relevan | Perlu dibuktikan di perangkat |
| --- | --- | --- |
| [CLI reference](https://code.claude.com/docs/en/cli-reference) | Print, stream-json, safe mode dan session persistence | Dukungan gabungan flag, waktu dan biaya |
| [SDK TypeScript](https://code.claude.com/docs/en/agent-sdk/typescript) | SDKAssistantMessage dan SDKUsageReport bersifat kondisional. Tipe laporan eksperimental tersedia di SDK 0.3.273 ke atas | Bentuk stream CLI aktual dan ketersediaan meter. Nomor versi SDK bukan nomor CLI |
| [Status line](https://code.claude.com/docs/en/statusline) | Jendela opsional dan reset dalam detik Unix | Kemunculan setelah respons pertama dan kompatibilitas status line lama |
| [Hooks](https://code.claude.com/docs/en/hooks) | Exec form dengan args, PermissionRequest, notifikasi tertunda dan Interrupt mulai CLI 2.1.335 | Host dan versi yang menerima event serta urutan keputusan |
| [Desktop](https://code.claude.com/docs/en/desktop) dan [settings](https://code.claude.com/docs/en/settings) | Lingkungan lokal, profil konfigurasi dan cakupan pengaturan | Isolasi profil serta event Desktop lokal |
| [Instruksi proyek](https://code.claude.com/docs/en/memory) | Impor file instruksi dengan @ | Pastikan instruksi repo terbaca |

Sebelum distribusi, tinjau kembali [ketentuan Claude Code](https://code.claude.com/docs/en/legal-and-compliance) dan [harga model](https://platform.claude.com/docs/en/about-claude/pricing). Jangan mengunci tarif dari contoh screenshot.

## Microsoft

- [Rust di Windows](https://learn.microsoft.com/en-us/windows/dev-environment/rust/setup) untuk toolchain dan prasyarat MSVC.
- [Extended window styles](https://learn.microsoft.com/en-us/windows/win32/winmsg/extended-window-styles), [SetWindowPos](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowpos) dan [SetWindowRgn](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowrgn) untuk window pasif, posisi dan region. Verifikasi perilaku klik di mesin nyata.
- [CreateSwapChainForComposition](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_2/nf-dxgi1_2-idxgifactory2-createswapchainforcomposition) untuk syarat pembuatan swap chain. Performa tetap perlu diukur.
- [Named pipe security](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights) untuk pemeriksaan akses dan descriptor eksplisit.
- [Media session](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssession), [ISimpleAudioVolume](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nn-audioclient-isimpleaudiovolume) dan [IAudioMeterInformation](https://learn.microsoft.com/en-us/windows/win32/api/endpointvolume/nn-endpointvolume-iaudiometerinformation) untuk pemisahan kontrol transport, volume dan meter.

## Rujukan untuk ditinjau saat fitur dimulai

Periksa [Open-Meteo](https://open-meteo.com/en/terms) dan [LRCLIB](https://lrclib.net/docs) terkait ketersediaan, atribusi, privasi, penyimpanan dan penggunaan komersial sebelum aktivasi. Jangan menganggap akses API otomatis memberi hak redistribusi konten.

## Tambahan riset 1.5 · 27 Desember 2026

- [Riset agen](RISET-AGEN.md) mencantumkan rujukan langsung ke Codex Hooks, App Server, Desktop Windows, Claude Code, Antigravity, Gemini CLI, GitHub Copilot dan format hook portabel.
- [Rancangan pergantian kartu](ANIMASI-KARTU.md) mengacu pada DirectComposition dan preferensi gerak Windows. Durasi dan lapisan merupakan hipotesis UX.
- [Musik dan lirik](MUSIK-DAN-LIRIK.md) memuat referensi Windows Media Control, kebijakan dan panduan resmi Spotify serta dokumentasi LRCLIB. Ketentuan harus diperiksa kembali sebelum distribusi.

## Tambahan 1.6

- [Implementasi Claude di WacOS](https://github.com/renzyxreal/WacOS/blob/a3b23a4c0bf41bf5ab3d21323777216c496dc336/rust-teste/shell/src/ilha_claude.rs) dan [catatan per fungsi](WACOS-CLAUDE.md).
- [Claude Code Agent View](https://code.claude.com/docs/en/agent-view) untuk kandidat rekonsiliasi sesi dan [ReadDirectoryChangesW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-readdirectorychangesw) untuk opsi pemantau perubahan lokal.
- [Pusat bantuan Nusa](https://nusalabs.app/help/) sebagai referensi perilaku. Angka 15 MB merupakan masukan pemilik untuk merumuskan [target performa](PERFORMA.md).
