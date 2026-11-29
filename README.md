# GameHub

Aplikasi web lokal untuk katalog game PC, survei sponsor, hadiah poin, dan giveaway komunitas. Rust (Axum) merender halaman HTML dan memproses formulir. Pico CSS 2.1.1 disimpan sebagai konstanta Rust dan dilayani dari server lokal. SQLite menyimpan data, sementara Python 3 menjalankan simulasi OOP.

## Jalankan

Siapkan Rust stable, toolchain C untuk build SQLite, dan Python 3.10 atau lebih baru. Jalankan dari root repo.

```bash
cargo run
```

Buka <http://127.0.0.1:3000> dan klik **Daftar Member**. Aplikasi membuat `gamehub.db` saat pertama dijalankan. Katalog dan daftar hadiah tersedia dari awal. Admin dan Game Master mengisi promo, survei, giveaway, dan stok serial.

## Buat akun staf

Jalankan dari root repo agar perintah memakai database yang sama. Terminal akan meminta dan mengonfirmasi kata sandi secara tersembunyi.

```bash
cargo run -- user-add admin admin_lokal
cargo run -- user-add gm gm_lokal
```

Buka menu **Masuk** dengan akun yang dibuat. Registrasi dari web membuat akun Member. Kata sandi minimal 12 karakter dan disimpan sebagai hash Argon2id. GameHub mendengarkan di loopback untuk pemakaian lokal. Cadangkan `gamehub.db` untuk menyimpan akun dan transaksi.

| Portal | Fitur |
| --- | --- |
| Guest | Katalog, pencarian, filter platform, promo, dan cek kompatibilitas PC |
| Member | Survei, saldo, redeem, brankas serial, dan pendaftaran giveaway |
| Game Master | Publikasi dan approval giveaway, stok serial, serta audit |
| Admin | Publikasi promo, manajemen survei, dan simulasi lewat Python |

## Mode demo

```bash
cargo run -- --demo
```

Mode ini memakai `gamehub-demo.db` dan menyediakan switcher empat role. Promo, survei, giveaway, serta serial bawaan merupakan data simulasi. Jalankan salah satu mode pada satu waktu karena keduanya memakai port 3000.

## Simulasi Python

```bash
python3 python_oop/gamehub_oop.py --json
```

Panel **Python OOP** di Admin menjalankan skrip yang sama. Laporan simulasi tersimpan di database tanpa mengubah saldo member.

Pico CSS didistribusikan dengan lisensi MIT yang disertakan di `src/page/pico.rs`. Hak atas gambar sampul game mengikuti pemilik masing-masing.
