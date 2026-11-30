# GameHub

**GameHub** adalah portal lokal untuk menemukan diskon dan promo game PC, membandingkan harga marketplace, menjalankan survei sponsor, serta menukar poin dengan game key. Axum merender antarmuka dari Rust, SQLx menyimpan data ke MySQL/MariaDB, dan **Python Logic** membaca database yang sama untuk simulasi transaksi.

[Desain GameHub di Figma](https://www.figma.com/design/XESNu5XEdi44cNscXwgiqa/GameHub?node-id=2036-2&t=5mC0Ke0sLOqna3xO-1)

| Portal | Alur utama |
| --- | --- |
| **Guest** | Katalog, pencarian, filter genre dan platform, bandingkan harga, kalender, FAQ, dan cek spesifikasi PC |
| **Member** | Survei, riwayat poin, redeem, brankas key, giveaway, chat, wishlist, notifikasi, dan peringkat |
| **Game Master** | Kelola giveaway, approve/reject pendaftaran, tambah stok key, audit, moderasi chat, dan sanksi |
| **Admin** | Kelola katalog, akun, dan survei, terbitkan promo, pantau trafik lokal, dan jalankan Python Logic |

## Jalankan secara lokal

Siapkan **Rust stable (1.89+)**, **Python 3.10+**, dan **XAMPP** atau MySQL/MariaDB lokal. Jalankan dari folder GameHub di branch `main`.

**Linux dan macOS**

```bash
python3 setup.py
```

**Windows PowerShell**

```powershell
py -3 setup.py
```

Buka [http://127.0.0.1:3000](http://127.0.0.1:3000). Launcher memakai database yang sudah aktif. Jika MySQL belum berjalan, ia mencoba menyalakan instalasi XAMPP yang ditemukan. Di Linux, ia juga bisa menyalakan layanan MariaDB atau MySQL bawaan distro. Linux dan macOS mungkin meminta kata sandi administrator ketika menyalakan layanan.

Jika XAMPP terpasang di lokasi khusus, atur `XAMPP_HOME` ke folder instalasinya. Di macOS, gunakan folder `xamppfiles`. Alamat koneksi bawaan adalah `mysql://root:@127.0.0.1:3306/gamehub_db`. Jika instalasi kamu memakai port atau login berbeda, atur `DATABASE_URL` sesuai konfigurasi MySQL. GameHub membuat database dan tabel saat pertama dijalankan.

**Jika MySQL sudah aktif**, kamu juga bisa memakai `cargo run`. Di Linux dengan XAMPP standar, perintah manual untuk menyalakan database adalah:

```bash
sudo /opt/lampp/lampp startmysql
cargo run
```

## Akun

GameHub memakai login akun biasa saat dijalankan. Buat akun Member lewat **Daftar Gratis** atau buat akun dengan role tertentu dari terminal:

```bash
python3 setup.py user-add member rizky
python3 setup.py user-add gm hana
python3 setup.py user-add admin bima
```

Di Windows, ganti `python3` dengan `py -3`. Jika MySQL sudah aktif, perintah yang sama bisa dijalankan dengan `cargo run -- user-add <member|gm|admin> <username>`. Terminal meminta kata sandi dan konfirmasinya tanpa menampilkan karakter. Kata sandi wajib diisi dan maksimal 128 byte. Di halaman **Masuk**, tautan **Login Game Master** dan **Admin** membuka layar login masing-masing. Member bisa membuat kode pemulihan di **Profil**.

Untuk melihat data contoh dari desain, jalankan `python3 setup.py --demo`, kemudian buka [Portal Demo](http://127.0.0.1:3000/demo). Mode ini memakai database `gamehub_demo` jika `DATABASE_URL` kosong. Saat mengatur URL sendiri, arahkan demo ke database khusus. Key stok bertanda `DEMO-` tersedia untuk mencoba redeem.

## Gambar promo

Di **Admin → Notifikasi game gratis**, isi detail promo dan pilih **Gambar Promo**. Pilihan JPG, PNG, atau WebP hingga 768 KB langsung tampil di pratinjau. Setelah diterbitkan, GameHub menyimpan gambar di MySQL dan menampilkannya di Beranda, katalog, dan detail game. Pilihan gambar bisa dikosongkan untuk menggunakan sampul yang sudah tersedia.

## Python Logic

Tambahkan `--with-logic` saat menjalankan launcher untuk memasang PyMySQL ke `.venv` dan menyambungkannya ke GameHub.

```bash
python3 setup.py --with-logic
```

Di Windows gunakan `py -3 setup.py --with-logic`. Dari **Admin → Python Logic**, pilih akun Member dan jalankan simulasi. Rust menyimpan hasil JSON ke tabel `logic_sync` melalui `POST /api/internal/sync-logic`. Endpoint `/api/internal/sync-oop` tersedia untuk pemanggil lama. Simulasi membaca MySQL dan menghasilkan laporan. Saldo, stok, dan data key yang asli ditangani oleh transaksi Rust.

Untuk menjalankan laporan langsung setelah memasang dependensi, gunakan `.venv/bin/python python_logic/gamehub_logic.py --json` di Linux/macOS atau `.\.venv\Scripts\python.exe python_logic\gamehub_logic.py --json` di Windows.

## Pengaturan akun dan kompatibilitas PC

- Member: buka **Profil → Pengaturan Profil**. Admin dan Game Master: gunakan **Pengaturan Akun** di sidebar.
- Mode gelap, terang, atau mengikuti sistem; pilih satu dari enam warna aksen. Preferensi, nama tampilan, dan bio disimpan di MySQL per akun. Animasi dapat dinonaktifkan dan mengikuti preferensi reduced motion sistem.
- Perubahan kata sandi memerlukan kata sandi saat ini. Sesi lain dibatalkan setelah perubahan.
- Pada detail game, **Cek spesifikasi PC** menjalankan `python_logic/compatibility.py` melalui Rust, dengan hasil per komponen untuk minimum dan rekomendasi. Tidak memerlukan paket Python tambahan.
- Untuk menambahkan data resmi: **Admin → Kelola Katalog Game → Sunting → Spesifikasi PC**. Isi minimum dan rekomendasi. Data bawaan hanya mencakup Cyberpunk 2077; model CPU/GPU yang tidak tercatat ditandai untuk verifikasi manual, bukan ditebak.
- Uji mandiri mesin kompatibilitas: `python3 python_logic/compatibility.py --selftest`.

## Pilih launcher

- **Standard:** `python3 setup.py --with-logic` — beranda dan katalog lokal, cocok untuk presentasi offline. Sinkronisasi marketplace tetap dapat dijalankan manual oleh admin.
- **Full:** `python3 setup_full.py` — beranda storefront live, sinkronisasi otomatis setiap 15 menit, Python Logic diaktifkan otomatis. Membutuhkan internet untuk data promo, kurs, dan gambar toko.
- Kedua launcher memakai database lokal yang sama, tidak perlu membuat akun baru. Jalankan satu mode pada satu waktu karena port sama. Pada Windows gunakan `py -3 setup.py --with-logic` atau `py -3 setup_full.py`.
- Full tetap menyediakan katalog lama melalui `/local` dan `/catalog`, serta seluruh portal anggota, GM, dan admin.
- Harga IDR asli tidak dikonversi ulang; mata uang asing dikonversi memakai kurs referensi Frankfurter. Harga estimasi bukan jaminan harga checkout. Saat kurs gagal, tidak ada angka Rupiah karangan.
- Storefront memiliki sampul dari CDN toko (jika tersedia), pencarian, filter toko, urutan harga/diskon/nama, dan pagination 12 penawaran. Harga besar disingkat, angka lengkap ada pada tooltip.
- Uji konversi: `python3 python_logic/marketplace.py --selftest`. Uji Rust: `cargo test --locked`.

## Panel staf per edisi

Standard dan demo mempertahankan shell dan alur panel yang ada (berbasis mockup Figma). Full menggunakan sidebar operasional berkelompok, tipografi sistem, dan dashboard baru dengan data database lokal.

- Admin Full: `/admin` membuka ringkasan akun, katalog, promo, survei, trafik tujuh hari, status sinkronisasi terakhir, dan audit. Publikasi promo pindah ke `/admin/promotions`; analitik tetap di `/admin/analytics`.
- GM Full: `/gm` membuka ringkasan antrean, laporan chat, stok key, giveaway, sanksi, dan klaim. Antrean keputusan ada di `/gm/approval`; moderasi, inventori, dan audit tetap tersedia.
- Standard tetap menggunakan `/admin` untuk publikasi promo dan `/gm` untuk approval. Tidak ada perubahan skema database untuk dashboard ini.
- Seluruh angka Full berasal dari query MySQL, bukan statistik contoh. Trafik adalah pageviews lokal, bukan pengunjung unik atau transaksi marketplace.

## Integrasi marketplace dan notifikasi

- Halaman `/marketplace` menampilkan penawaran dari endpoint publik Steam Store, Epic Games Store dan GOG. Akses juga tersedia dari footer dan halaman perbandingan harga.
- Admin → Integrasi Marketplace menyediakan status tiap sumber dan tombol sinkronisasi manual. Mode Full mencoba sinkronisasi saat server dinyalakan, lalu setiap 15 menit. Standard dan demo tidak menjalankan sinkronisasi otomatis.
- Python mengambil data melalui HTTPS tanpa API key atau paket tambahan. Steam menampilkan diskon pilihan, Epic promo gratis aktif, GOG diskon katalog. Data regional Indonesia digunakan; GOG meminta USD. Harga asing ditampilkan sebagai estimasi Rupiah dengan tanggal kurs.
- Snapshot live dipisahkan dari katalog manual. Jika sumber gagal, snapshot sebelumnya dipertahankan dan status menunjukkan kegagalan. Endpoint storefront publik dapat berubah dan bukan kontrak API resmi yang dijamin stabil.
- Member menerima pengumuman promo jika pengaturan promo aktif, serta notifikasi pribadi untuk survei, redeem, dan keputusan GM. Badge dan toast diperbarui tiap 15 detik ketika halaman terlihat; tandai semua dibaca di Pusat Notifikasi.
- Tidak ada klaim otomatis, login marketplace, email atau push ketika browser ditutup. Server dan internet harus aktif untuk sinkronisasi.
- Tes koneksi lokal: `python3 python_logic/marketplace.py` (JSON hasil tiap sumber). Periksa juga `cargo check --locked`.

## Struktur

| Lokasi | Isi |
| --- | --- |
| `setup.py` | Startup database lokal, peluncuran GameHub, dan setup Python Logic opsional |
| `src/main.rs` | Server loopback, route, dan pencatatan trafik lokal |
| `src/auth.rs` | Cookie session, registrasi, login, dan pemulihan kata sandi |
| `src/db.rs` | SQLx, inisialisasi schema, seed, dan buku transaksi poin |
| `src/views/` | Markup, stylesheet, script UI, dan tampilan empat portal |
| `src/routes/` | Mutasi katalog, survei, redeem, giveaway, wishlist, chat, dan sanksi |
| `python_logic/` | Model kelas, simulasi polymorphism, serta snapshot MySQL |

`cargo check --locked` memeriksa kompilasi. Aplikasi melayani stylesheet dan script dari Rust, serta font dan gambar dari folder `static/`. Build dan runtime tidak memerlukan Node.js. Kunjungan ke toko melalui tautan marketplace memerlukan internet.

## Data desain

GameHub menggunakan sampul, tipografi JetBrains Mono dan Silkscreen, serta katalog, harga, dan spesifikasi yang terlihat di frame terkait. Profil Minimum dan Rekomendasi disediakan untuk Cyberpunk 2077, sesuai tabel lengkap pada desain. Data angka contoh analitik ditampilkan di akun demo. Trafik dari aplikasi ini dicatat terpisah di MySQL. Survei dan notifikasi menggunakan alur lokal. Feed marketplace, panggilan balik sponsor, dan push eksternal ditampilkan di desain sebagai konsep.

Gambar game mengikuti hak pemilik masing-masing. Lisensi font ada di `static/fonts/`. Lisensi Pico CSS ada di `src/views/pico.rs`.
