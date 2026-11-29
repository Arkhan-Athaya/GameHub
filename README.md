# GameHub

**GameHub** adalah portal lokal untuk menemukan diskon dan promo game PC, membandingkan harga marketplace, menjalankan survei sponsor, serta menukar poin dengan game key. Axum merender antarmuka dari Rust, SQLx menyimpan data ke MySQL/MariaDB, dan **Python Logic** membaca database yang sama untuk simulasi transaksi.

[Desain GameHub di Figma](https://www.figma.com/design/XESNu5XEdi44cNscXwgiqa/GameHub?node-id=2036-2)

| Portal | Alur utama |
| --- | --- |
| **Guest** | Katalog, pencarian, filter genre dan platform, bandingkan harga, kalender, FAQ, dan cek spesifikasi PC |
| **Member** | Survei, riwayat poin, redeem, brankas key, giveaway, chat, wishlist, notifikasi, dan peringkat |
| **Game Master** | Kelola giveaway, approve/reject pendaftaran, tambah stok key, audit, moderasi chat, dan sanksi |
| **Admin** | Kelola katalog dan survei, terbitkan promo, pantau trafik lokal, dan jalankan Python Logic |

## Jalankan secara lokal

Siapkan Rust stable (edisi 2021, Rust 1.89 atau lebih baru), Python 3.10 atau lebih baru, dan MySQL/MariaDB. Dari panel XAMPP, nyalakan **MySQL**. Server database juga bisa dijalankan mandiri tanpa Apache. GameHub menghubungi database melalui TCP ke `127.0.0.1:3306`.

| Sistem | Menyalakan database |
| --- | --- |
| Linux | Start **MySQL Database** pada XAMPP, atau jalankan layanan MariaDB bawaan distro. |
| Windows | Klik **Start** di baris **MySQL** pada XAMPP Control Panel. Siapkan Rust dengan linker MSVC. |
| macOS | Start **MySQL Database** pada XAMPP Manager, atau jalankan MySQL/MariaDB lokal. Siapkan Xcode Command Line Tools untuk kompilasi. |

### Linux dan macOS

```bash
python3 -m venv .venv
.venv/bin/python -m pip install -r python_logic/requirements.txt
export GAMEHUB_PYTHON="$PWD/.venv/bin/python"
cargo run
```

### Windows PowerShell

```powershell
py -3 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r python_logic\requirements.txt
$env:GAMEHUB_PYTHON = "$PWD\.venv\Scripts\python.exe"
cargo run
```

Buka [http://127.0.0.1:3000](http://127.0.0.1:3000). Rust membuat database, tabel, dan seed saat dijalankan pertama kali. Alamat database bawaan adalah `mysql://root:@127.0.0.1:3306/gamehub_db`. Atur `DATABASE_URL` jika username, password, atau port MySQL kamu berbeda. Akun database perlu izin membuat database dan tabel.

## Demo dan akun lokal

- Tombol **Guest / Member / Game Master / Admin** mengalihkan portal demo dengan sekali klik. Key stok bertanda `DEMO-` disediakan untuk mencoba alur redeem. Harga dan promo seed adalah snapshot desain.
- **Daftar Gratis** membuat akun Member lokal. Dari **Profil**, buat kode pemulihan satu kali untuk dipakai pada layar **Reset Kata Sandi**.
- Gunakan database terpisah melalui `DATABASE_URL` untuk menjalankan mode akun lokal tanpa role switcher. Jalankan `cargo run -- --live` untuk mode tersebut.
- Akun staf lokal bisa dibuat dari terminal dengan `cargo run -- user-add admin admin_lokal` atau `cargo run -- user-add gm gm_lokal`. Gunakan `DATABASE_URL` yang sama dengan server yang akan dipakai.

## Python Logic

```bash
.venv/bin/python python_logic/gamehub_logic.py --json
```

Di Windows gunakan `.\.venv\Scripts\python.exe` untuk menjalankan perintah serupa. Dari portal **Admin → Python Logic**, pilih akun Member lalu jalankan simulasi. Rust menyimpan hasil JSON ke tabel `logic_sync` melalui `POST /api/internal/sync-logic`. Endpoint `/api/internal/sync-oop` tersedia untuk pemanggil lama. Laporan hanya memuat hasil simulasi. Saldo, stok, dan data key yang asli ditangani oleh transaksi Rust.

## Struktur

| Lokasi | Isi |
| --- | --- |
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
