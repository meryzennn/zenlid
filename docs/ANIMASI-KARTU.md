# Gerak kartu · Satu pekerjaan di depan, yang lain tetap terlihat

**Usulan desain 1.6 · Angka waktu dan jarak adalah titik awal pengujian. [Pratinjau HTML](../design/Zenlid-Prototype-v1.6.html) menyimulasikan gerak notch. Rendering native belum diuji.**

## 1. Bentuk yang dilihat pengguna

Saat tiga pekerjaan berjalan, notch tetap menempel di atas layar. Cover, indikator suara dan judul lagu berada di kiri. Di kanan terlihat satu kartu penuh, dua tepi kartu di belakang dan penanda `1/3`. Setiap pergantian membuat kartu depan turun sedikit, mengecil dan kembali ke belakang. Kartu kedua naik ke bidang depan. Musik, jam, ukuran jendela dan posisi klik tetap diam.

| Waktu contoh | Bagian kiri | Kartu depan | Urutan di belakang |
| --- | --- | --- | --- |
| 0,00 dtk | Cover dan judul lagu | `Codex · Working · 1/3` | Claude, Antigravity |
| 4,00–4,32 | Tetap | Codex mundur, Claude maju | Antigravity naik satu tingkat |
| 4,32–8,32 | Tetap | `Claude · 5h 62% · 2/3` | Antigravity, Codex |
| 8,32–8,64 | Tetap | Claude mundur, Antigravity maju | Codex naik satu tingkat |
| 8,64–9,20 | Tetap | `Antigravity · Background · 3/3` | Codex, Claude |
| 9,20 | Tetap | Claude meminta izin. `Claude · Needs you` tampil segera | Rotasi berhenti |
| 11,00 | Tetap | Host mengonfirmasi aktivitas lanjut. Claude kembali Working | Mulai jeda baca penuh, lalu kembali ke antrean |

Contoh durasi dan kuota bersifat sintetis. Pada ukuran sempit, pertahankan nama pendek, status penting dan jumlah. Hilangkan durasi, lalu meter, lalu ringkasan judul. Jangan menimpa cover dengan kartu. Teks panjang memakai elipsis.

## 2. Layout dalam DIP

- **Tertutup.** Ukuran sekarang ada di [DESIGN.md](../DESIGN.md) (K38). Usulan awal: tinggi tetap 32. Pada lebar 440, sisakan 12 di kiri dan kanan, 228 untuk media, 12 jarak antarzona dan 176 untuk kartu. Sampul 22 × 22 dipusatkan vertikal. Batasi tinggi kartu utama ke 22 agar tepi belakang tetap muat. Pada 220 DIP, contoh pembagian 10 + 76 + 8 + 116 + 10. Hilangkan judul jika perlu. Ukur font aktual sebelum memilih format.
- **Terbuka.** Lebar panel 540. Sisakan ruang isi 504. Kartu utama maksimal 504 × 82 dengan ruang susunan tambahan 14 di bawahnya. Tampilkan nama provider, host terverifikasi, alias proyek, status, durasi dan meter terpilih. Daftar sesi di bawah tetap stabil. Empat kolom statistik Claude hanya tampil bila konteks Claude dipilih dan datanya tersedia.
- **Tampilan rapat.** Untuk empat sesi atau lebih, gambar maksimal tiga bidang dan angka `+N` untuk jumlah di luar ketiganya di panel. Indikator `i/n` di notch memakai indeks daftar stabil, tidak dihitung dari urutan lapisan layar. Sepuluh sesi tidak membutuhkan sepuluh surface.
- **Identitas.** Gunakan ikon geometris orisinal dan nama singkat. Ring aktivitas luar berputar hanya untuk sesi `Working` yang sedang ditampilkan; tanda agen tetap diam. Warna memberi aksen tambahan. Gunakan oranye untuk perhatian dan merah untuk kegagalan. Semua status punya label teks. Sediakan opsi penyamaran nama proyek saat berbagi layar.

## 3. Koreografi selama 320 ms

Nilai berikut berlaku untuk panel. Untuk notch tertutup, perkecil translasi vertikal sesuai tabel. Gunakan koordinat lokal dengan y positif ke bawah, pivot di tengah kartu. Hanya kartu depan yang menampilkan teks lengkap. Kartu lain berupa bidang gelap dengan tepi tipis pembeda.

| Lapisan diam | Skala | Y panel | Y notch | Opasitas bidang | Teks |
| --- | --- | --- | --- | --- | --- |
| Depan | 1,00 | 0 | 0 | 1,00 | Penuh |
| Kedua | 0,96 | +7 | +2 | 0,78 | Tersembunyi |
| Ketiga | 0,92 | +14 | +4 | 0,52 | Tersembunyi |

| Rentang | Kartu keluar A | Kartu masuk B | Lapisan lain |
| --- | --- | --- | --- |
| 0–80 ms | Bergerak ke bawah 3 DIP pada panel atau 1 DIP di notch. Teks memudar sampai nol | Naik sedikit dan mulai membesar | C tetap di belakang |
| 80–144 ms | Bidang menyusut sampai skala 0,94. Redupkan saat melintas | Bergerak menuju skala 0,98 | Ganti urutan saat teks kedua kartu tidak terlihat dan bidang keluar tertutup |
| 144–256 ms | Pindah ke tujuan belakang | Capai skala 1 dan y = 0. Mulai munculkan teks setelah 160 ms | C bergerak ke lapisan kedua |
| 256–320 ms | Tetap di belakang | Teks tajam penuh, posisi akhir tepat pada piksel fisik | Hapus visual sementara dan hentikan present transisi |

Arah maju mengikuti urutan `A, B, C → B, C, A`. Untuk dua kartu, A langsung berakhir di tingkat kedua. Untuk lebih dari tiga, A pindah ke akhir antrean virtual dan D masuk ke tingkat ketiga. Arah mundur memakai urutan terbalik dan mengangkat kartu terakhir dari belakang. Hindari menukar dua blok teks saat keduanya masih terbaca.

Gunakan interpolasi mulus berbasis waktu monoton, misalnya kurva ease-in-out untuk translasi dan skala. DirectComposition dapat menangani transform dan opacity pada visual terpisah. Render teks dengan DirectWrite pada resolusi tujuan. Jangan menganimasikan ukuran HWND untuk berpindah kartu. Pegas notch memakai response 0,42 detik dengan damping berbeda menurut arah perubahan. Jangan menghitung pergerakan dari hitungan frame.

## 4. Aturan memilih kartu

1. **Tanpa pekerjaan.** Tampilkan ringkasan terakhir yang masih valid atau jam. Tidak ada rotasi. Satu pekerjaan memakai satu kartu tanpa timer rotasi.
2. **Dua atau lebih.** Masukkan satu kartu per sesi induk aktif. Susun menurut waktu pertama aktif, lalu ID lokal sebagai pengikat urutan. `Working` dan `Background` ikut antrean. Event alat dan pembaruan kuota tidak mengurutkan ulang. Kartu baru masuk di belakang.
3. **Rotasi.** Notch tertutup menunggu 4 detik setelah gerakan selesai. Usulan pilihan 2–10 detik atau Off. Panel terbuka, hover, drag, menu atau pilihan manual menahan rotasi. Gunakan panah kecil khusus tumpukan untuk maju dan mundur. Roda di atas tumpukan mengganti kartu, roda di luar tumpukan mengikuti aturan halaman.
4. **Perhatian.** Permintaan yang terkonfirmasi mendahului pin dan rotasi. Kabar pertama tampil segera, tanpa menunggu animasi. Kunci sampai host memberikan bukti penyelesaian. Jika beberapa menunggu, prioritaskan yang tertua. Panel Music yang terbuka tetap di Music dengan baris peringatan di atas. Jangan membacakan lirik atau memindahkan tab karena ada izin.
5. **Setelah izin.** Kembalikan pin jika masih relevan. Tanpa pin, beri kartu terkini satu interval penuh. Bila sumber hilang, hapus tindakan yang kedaluwarsa dan tampilkan `Check host`. Jangan mengirim keputusan.
6. **Gangguan di tengah transisi.** Jika B hilang sebelum penggantian lapisan, batalkan menuju A bila masih valid. Bila A hilang, selesaikan menuju B. Jika keduanya hilang, pilih kartu valid berikutnya. Jika tersisa nol, kosongkan tampilan. Pergantian manual berturut-turut digabung menuju tujuan terbaru dengan posisi visual saat ini sebagai awal.
7. **Klik ketika bergerak.** Pada pointer down, bekukan tujuan dan identitas kartu yang masih terbaca. Jika teks sedang kosong, klik membuka daftar Agents tanpa memilih sesi. Bila identitas tujuan hilang sebelum pointer up, jangan mengaktifkan kartu pengganti.
8. **Fullscreen dan tidur.** Hentikan present dan timer rotasi. Saat kembali, rekonsiliasi status terbaru, abaikan putaran yang terlewat dan tunggu satu interval baca. Jangan mengulang rangkaian animasi lama.

### Jumlah sesi banyak

Untuk N kartu, waktu menunggu satu putaran sekitar N × 4,32 detik. Sepuluh sesi dapat memerlukan sekitar 43 detik. Karena itu, selalu sediakan daftar langsung dan pintasan ke permintaan tertua. Status mendesak tidak boleh bergantung pada rotasi.

## 5. Aksesibilitas dan pembuktian

- Bila animasi Windows dimatikan, usulan bawaan adalah menghentikan rotasi otomatis. Perpindahan manual memakai pergantian langsung atau fade maksimal 150 ms. Perhatian tetap langsung terlihat. Hindari pengumuman pembaca layar pada setiap rotasi kosmetik.
- Bandingkan simulasi pada 60, 100 dan 165 Hz. Uji skala 100/125/150%, lebar minimum, satu sampai sepuluh sesi, dan judul panjang. Catat frame interval aktual ketika ada gambar bergerak. Cincin aktivitas 30 fps tidak menjadi patokan untuk pergerakan kartu.
- Uji permintaan masuk pada 70, 140, 220 dan 310 ms. Frame berikutnya harus menunjukkan perhatian dengan identitas benar, tanpa kilatan nama sebelumnya. Uji pointer yang menekan A ketika B akan muncul. Tidak boleh salah membuka sesi.
- Uji halaman Music selama 20 peralihan. Posisi cover, waktu putar, kontrol dan baris lirik yang diizinkan tidak boleh dipengaruhi rotasi. Saat semua sesi selesai dan musik berhenti, tidak ada frame berulang tanpa perubahan data.

Dasar teknis untuk eksperimen tersedia di [DirectComposition](https://learn.microsoft.com/en-us/windows/win32/directcomp/directcomposition-portal) dan [pengaturan animasi Windows](https://learn.microsoft.com/en-us/uwp/api/windows.ui.viewmanagement.uisettings.animationsenabled). Semua angka gerak di atas merupakan usulan Zenlid.
