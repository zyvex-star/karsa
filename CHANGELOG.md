# Changelog

## Website
Kedua tangan kucing di navbar mengikuti menu yang sedang aktif.
Kucing berkeliaran di kartu profil halaman Tentang dan mencakar nama.
Kucing di atas navbar bisa dielus, semua command tampil per kategori, dan halaman Tentang dirancang ulang.
Halaman Tentang di `website/about.html`.

## 0.2.1
Logo di header Karsa Web, highlight ketuk bawaan browser dihilangkan, dan website resmi di folder `website/`.

## 0.2.0
`karsa run`: Karsa di browser dengan splash terminal, semua command, dan kirim foto.

## 0.1.1
Installer beranimasi (termasuk di Termux), dan `/update` kini selalu mengenali repo tanpa setelan tambahan.

## 0.9.0
`/bubble` dengan 150 template dan label sendiri; durasi kerja tampil sebagai menit dan detik; 50 theme baru (total 100); terminal dipulihkan penuh bila aplikasi crash.


## 0.8.0
`/menu` (`Ctrl+K`) untuk mencari command per kategori, `/help` dan daftar `/` dikelompokkan, serta `/notify on|off|test` (Termux perlu aplikasi Termux:API dan `pkg install termux-api`).


## 0.7.0
kode tampil dalam kotak dengan nomor baris dan warna sintaks; `write_file` menampilkan isi file, `edit_file` menampilkan diff, dan `/cat` memakai kotak yang sama.


## 0.6.0
percakapan tampil sebagai bubble chat dengan markdown ringan, indikator "sedang berpikir", output tool diringkas (`Ctrl+O` untuk membuka), header ringkas di layar sempit, dan skill yang memanggil skill lain (misalnya `grill-me` → `grilling`) kini disertakan otomatis.


## 0.5.1
`/skill install` kini memasang secara global ke `~/.karsa/skills`, jadi tersedia di semua folder dan sesi. Tambahkan `--local` untuk memasang hanya di proyek aktif (`.karsa/skills`).


## 0.5.0
ketik `@` untuk memilih skill terpasang atau file (`↑/↓`, `Tab`/`Enter`, `Esc`); kolom input baru dengan label mode, teks panjang turun baris, dan sorotan `@`. File rahasia (`.env`, `*.pem`, `*.key`, `auth.json`) tidak ditawarkan.


## 0.4.0
`/skill install` menerima `user/repo`, URL folder GitHub, URL `SKILL.md`, dan folder lokal; `/connect` dikelompokkan per kategori; provider baru DeepInfra, Vercel AI Gateway, dan Venice AI; `/update` mengecek versi dulu (`/update force` untuk memaksa).

### Catatan merilis update
1. Sekali saja: push proyek ke repo GitHub publik.
2. Naikkan `version` di `Cargo.toml` (dan `Cargo.lock`), commit, lalu `git tag vX.Y.Z && git push origin vX.Y.Z`.
3. Setelah workflow Release selesai, pengguna cukup menjalankan `/update`.

Binary dari workflow Release sudah tahu repo asalnya. Untuk build manual, isi `update_repo = "user/karsa"` di `~/.karsa/config.toml`.


## 0.3.0
katalog menjadi **108 command** dengan snapshot/rewind file, antrean prompt, policy allow/deny tersimpan, `/cd`, preset provider, token usage nyata, proses background, dan **auto-resume sesi per folder**. Pembaruan sebelumnya: palette `/` dan picker `/connect` kini menggulir mengikuti pilihan (`↑/↓`, `PageUp/PageDown`, dan scroll mouse), menampilkan indikator posisi, serta daftar provider bersih tanpa deretan URL. Ditambah **NVIDIA NIM** (`NVIDIA_API_KEY` / `NIM_API_KEY`).

