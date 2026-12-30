# Privasi dan keamanan

[Beranda](../README.md) · [Kontrak data](KONTRAK-DATA.md)

Dokumen ini mendefinisikan persyaratan implementasi. Setiap klaim privasi publik perlu dicocokkan dengan build rilis.

## Data minimum

| Informasi | Pemakaian | Penyimpanan dan penghapusan |
| --- | --- | --- |
| Kuota dan reset | Tampilan dan ambang | Cache meter terakhir di `limits.json`. Buang saat profil berubah atau pengguna menghapus data |
| Metadata sesi | Status, durasi dan folder | Memori selama sesi. Hapus pada SessionEnd |
| Transkrip lokal | Hanya field statistik yang diizinkan | Tidak menyalin transkrip. Indeks agregat sementara. Jangan merekam prompt atau keluaran alat |
| Pengaturan Claude | Connect dan Disconnect mulai v0.1 | Maksimal tiga backup lokal dengan perlindungan akses setara file asli. Jangan lampirkan ke laporan |
| Media | Kontrol lokal melalui Windows | Sampul sementara. Hanya untuk sumber sah dan pilihan eksplisit. Cache maksimal 20 MB bila hak penyimpanan jelas |
| Shelf | Menampilkan referensi berkas | Simpan lokasi lokal. Remove dan Clear tidak menghapus sumber |
| Lirik | Teks lagu yang sedang diputar. Mati secara bawaan | Judul, artis, album dan durasi dikirim ke LRCLIB.net sekali per lagu, sampai lima permintaan bila namanya perlu dicoba ulang. Berlaku untuk semua pemutar, termasuk Spotify dan browser. Hasilnya hanya di memori |
| Codex, Antigravity, omp | Status sesi setelah pengguna menekan Connect | Helper membaca payload hook dari agen lalu meneruskan hanya nama event, ID sesi, nama folder terakhir dan jenis alat yang dikenal. Prompt, jawaban dan perintah dibuang di helper dan tidak ditulis. Tidak ada permintaan jaringan. Ekstensi omp sendiri tidak mengirim prompt ke helper |
| Cuaca | Prakiraan untuk lokasi pilihan. Tampil secara bawaan, tetapi tidak ada permintaan sebelum lokasi dipilih | Koordinat yang dibulatkan ke dua desimal dikirim ke Open-Meteo.com dua kali per jam. Teks pencarian kota dikirim ke layanan yang sama. Prakiraan terakhir di `weather.json`, dihapus saat cuaca dimatikan. Kota dan koordinat pilihan ada di konfigurasi |
| Pembaruan | Daftar rilis Zenlid, lalu installer versi baru | Sekali sehari ke api.github.com dan github.com, menyala secara bawaan dan bisa dimatikan. Hanya nama dan versi Zenlid yang terkirim sebagai user agent. Installer disimpan di `%LOCALAPPDATA%\Zenlid\update` dan dihapus bila hash-nya salah |
| Clipboard v1.0 | Riwayat lokal opsional | Maksimal 20 item, DPAPI per pengguna, hormati penanda pengecualian dan sediakan Clear |
| Diagnostik | Kategori gagal, versi dan durasi | Tiga file maksimal 1 MB per file. Tidak ada pengiriman otomatis |

Jangan membuka file kredensial, Credential Manager, cookie atau variabel token. Jangan mencetak seluruh environment, stream CLI, stdin hook, prompt, argumen alat, judul lagu, koordinat, ID akun atau lokasi file pribadi. Gunakan data contoh untuk screenshot dan laporan masalah.

## Batas kepercayaan

- Jalankan CLI resmi melalui jalur absolut executable yang dipilih. Argumen tetap dan terpisah, tanpa shell. Jangan menjalankan teks dari kuota atau hook. Tolak lokasi yang tidak valid dan jangan menjalankan file dari folder Shelf secara otomatis.
- Batasi named pipe ke SID pengguna dengan descriptor eksplisit dan tolak klien remote. Nama berbasis SID sendiri tidak membuktikan identitas. Perlakukan proses lain dalam akun yang sama sebagai sumber input yang perlu divalidasi. Jika identitas penerima tidak dapat dipercaya, jangan mengirim data sensitif atau keputusan.
- Validasi ukuran, versi, tipe dan karakter kontrol. Tampilkan plain text. Jika penghilangan karakter bisa mengubah arti sebuah perintah, tampilkan peringatan dan arahkan ke host. Jangan menyetujui representasi yang dipotong.
- Batasi pembacaan transkrip pada lokasi yang diizinkan dalam profil aktif. Validasi lokasi akhir, termasuk ketika ada reparse point. Jika gagal, sembunyikan statistik sesi. Jangan menjelajah ke lokasi lain.
- Berkas sementara dan backup mengandung konfigurasi yang mungkin sensitif. Batasi akses, jangan memasukkan ke repo dan jangan mengembalikan backup tanpa verifikasi perubahan terbaru.

## Jaringan

Zenlid tidak memerlukan port masuk atau telemetri. Permintaan `/usage` dapat menyebabkan CLI resmi mengakses layanan Claude. Tampilkan hal ini saat integrasi diaktifkan. Untuk LRCLIB, jelaskan pengiriman judul, artis, album dan durasi sebelum aktivasi. Untuk cuaca, jelaskan pengiriman kota atau koordinat ke Open-Meteo. Lokasi otomatis memerlukan izin. Pembaruan GitHub dapat dimatikan. Jangan menyertakan input Claude dalam permintaan layanan lain.

## Beberapa agen dan media

Gunakan konteks profil berbeda untuk setiap adapter. Jangan membaca auth.json, menyalin kunci, memindai percakapan atau merekam layar. Buang prompt, jawaban model, argumen alat dan identitas pribadi di batas penerimaan. Setiap permintaan kuota melalui CLI atau App Server dapat memicu jaringan dari aplikasi tersebut. Jelaskan sebelum opt-in. Jangan mengakses akun hanya untuk menemukan jenis host.

Pemilik mengizinkan pencarian lirik untuk lagu dari Spotify (K35). Lagu tanpa artis atau durasi tidak dicari. Hindari cache permanen cover dan pisahkan data pemutar dari event agen. Lihat [batas sumber](MUSIK-DAN-LIRIK.md).

## Keputusan izin khusus Claude v0.5

Fase 0 dan v0.1 hanya mengamati. Mode keputusan harus mati secara bawaan. Persyaratan berikut berlaku sebelum keputusan di notch tersedia.

1. Hanya handler sinkron untuk permintaan interaktif yang didukung. Pisahkan dari pengamatan biasa. Buat identitas lokal sekali pakai per koneksi permintaan. Hubungkan UI dengan sesi, generasi, isi utuh dan deadline.
2. Saat ada dua permintaan, tampilkan yang tertua. Klik hanya berlaku untuk item yang terlihat. Saat item berubah, ulangi penundaan 500 ms dan pemeriksaan keterbacaan. Jangan mewariskan klik atau fokus.
3. Jangan menampilkan Allow jika perintah tidak lengkap, memuat informasi sensitif, berubah, tidak didukung, atau status host meragukan. Bila harus menggulir, tunggu sampai bagian terakhir terlihat. Tidak ada Allow All.
4. Saat timeout, batal, koneksi putus, host menjawab lebih dahulu, app berhenti atau layar tersembunyi, nonaktifkan kontrol dan abaikan jawaban terlambat. Jangan mengeluarkan keputusan otomatis. Host menjalankan aturan izinnya sendiri.
5. Bila korelasi, pembatalan atau jalur kembali tidak bisa dibuktikan pada sebuah host, pertahankan mode pemberitahuan pada host tersebut.

## Sebelum distribusi

Periksa fixture, paket ZIP, log dan tangkapan layar agar bebas informasi pribadi. Uji Disconnect, uninstall, pembatalan pembaruan dan penghapusan data lokal pada profil uji. Sediakan pilihan yang membedakan data aplikasi dari file milik pengguna. Tinjau izin dependensi dan aset serta syarat layanan eksternal.
