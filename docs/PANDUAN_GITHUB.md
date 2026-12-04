# Panduan GitHub: dari `git init` sampai `git push`

Panduan ini untuk Windows (PowerShell). Contoh memakai repo `muhamadivan1/rutin`.

## 1. Persiapan (sekali saja)

1. Pasang Git:
   ```powershell
   winget install --id Git.Git -e
   ```
   Tutup lalu buka lagi terminal setelah memasang, supaya perintah `git` dikenali.

2. Atur identitas yang akan tercatat di setiap commit:
   ```powershell
   git config --global user.name "Nama Anda"
   git config --global user.email "email-github-anda@example.com"
   git config --global init.defaultBranch main
   ```

3. Buat repository kosong di GitHub: buka https://github.com/new, isi nama `rutin`, lalu **jangan** centang "Add a README", ".gitignore", atau "license". Repo kosong mencegah konflik saat push pertama.

## 2. Push Pertama

> Pastikan prompt menunjukkan folder proyek (`PS D:\Projects\rutin>`). Menjalankan `git init` di folder yang salah (misalnya Downloads) akan membuat seluruh isi folder itu ikut terlacak.

```powershell
cd D:\Projects\rutin
git init
git status
```

Periksa daftar file di `git status`. File `.env`, `target/`, dan `*.db` **tidak boleh** muncul; semuanya sudah dikecualikan oleh `.gitignore`.

```powershell
git add .
git commit -m "chore: initialize Axum project with config, error handling, and health check"
git remote add origin https://github.com/muhamadivan1/rutin.git
git push -u origin main
```

Saat push pertama, Windows akan membuka jendela login GitHub (Git Credential Manager). Setelah login sekali, push berikutnya tidak perlu login lagi.

`-u` menghubungkan branch lokal `main` dengan `origin/main`, jadi selanjutnya cukup `git push`.

## 3. Alur Kerja Harian

```powershell
git status                     # file apa saja yang berubah
git diff                       # isi perubahannya
git add src/domain tests       # pilih file/folder yang mau di-commit
git commit -m "feat(domain): ..."
git push
```

Satu commit = satu perubahan yang utuh dan bisa dijelaskan dalam satu kalimat. Jalankan `cargo test` sebelum commit.

Setelah `git push`, buka tab **Actions** di GitHub untuk melihat hasil CI (format, clippy, test, build Docker). Tanda ✅ hijau berarti semuanya lulus.

## 4. Conventional Commits

Format pesan commit:

```
<tipe>(<cakupan opsional>): <ringkasan dalam bahasa Inggris, huruf kecil, tanpa titik>
```

| Tipe | Kapan dipakai | Contoh |
|---|---|---|
| `feat` | Fitur baru | `feat(checkins): add undo button` |
| `fix` | Perbaikan bug | `fix(streak): ignore check-ins on unscheduled days` |
| `docs` | Hanya dokumentasi | `docs: add UML diagrams` |
| `test` | Hanya menambah/mengubah test | `test(auth): cover logout` |
| `refactor` | Ubah struktur kode tanpa mengubah perilaku | `refactor(view): extract HabitView` |
| `chore` | Pekerjaan rutin: setup, dependensi | `chore: bump axum to 0.8.9` |
| `ci` | Konfigurasi CI | `ci: build Docker image in GitHub Actions` |
| `build` | Sistem build, Docker | `build: pin Rust version in Dockerfile` |

Manfaatnya: riwayat mudah dibaca, dan perubahan bisa dikelompokkan otomatis untuk changelog.

## 5. Urutan Commit Proyek Rutin

Riwayat proyek ini, dari yang pertama:

| No | Tahap | Pesan commit |
|---|---|---|
| 1 | Setup proyek | `chore: initialize Axum project with config, error handling, and health check` |
| 2 | Domain streak | `feat(domain): add schedule bitmask and streak calculation with unit tests` |
| 3 | Database | `feat(db): add SQLite schema, migrations, and repositories for users, habits, checkins` |
| 4 | Autentikasi | `feat(auth): add registration, login, and logout with argon2 and SQLite sessions` |
| 5 | CRUD habit | `feat(habits): add habit CRUD with icon, color, and weekday schedule` |
| 6 | Check-in HTMX | `feat(checkins): add HTMX daily check-in with streak and today progress` |
| 7 | Heatmap & statistik | `feat(stats): add 365-day heatmap, habit detail page, and dashboard stats` |
| 8 | Docker & test keamanan | `feat(docker): add Dockerfile, compose, healthcheck command, and security tests` |
| 9 | Dokumentasi & CI | `docs: add UML, BPMN, test plan, deploy guide, README, and GitHub guide` lalu `ci: add GitHub Actions for tests and Docker build` |
| 10 | Deploy | `build: add Render deployment configuration` |

Lihat riwayatnya kapan saja dengan:

```powershell
git log --oneline
```

## 6. Masalah yang Sering Terjadi

| Gejala | Penyebab | Solusi |
|---|---|---|
| `git` / `cargo` is not recognized | Terminal dibuka sebelum program dipasang | Tutup dan buka lagi terminal |
| `fatal: Unable to create '.../index.lock': File exists` | Ada proses git lain yang masih berjalan atau terhenti | Tutup proses git lain; jika tidak ada, hapus file `.git\index.lock` |
| Ratusan file asing muncul di `git status` | `git init` dijalankan di folder yang salah | Hapus folder `.git` di folder yang salah itu (bukan di proyek), lalu `cd` ke folder proyek |
| `rejected ... fetch first` saat push | Ada commit di GitHub yang belum ada di laptop | `git pull --rebase` lalu `git push` |
| CI merah di tab Actions | Test, format, atau clippy gagal | Buka log job yang gagal, perbaiki, commit, push lagi |
| Tidak sengaja meng-commit `.env` | `.gitignore` belum benar | `git rm --cached .env`, commit, lalu **ganti semua rahasia** di dalamnya karena sudah tersimpan di riwayat |

## 7. Menambahkan Screenshot ke README

1. Jalankan aplikasi (`cargo run`) atau buka link demo, login, dan buat beberapa habit.
2. Tekan `Win + Shift + S`, pilih area halaman, lalu simpan dengan Paint/Snipping Tool sebagai PNG:
   - `docs/images/dashboard.png`: halaman **Hari ini**
   - `docs/images/detail-habit.png`: halaman detail habit dengan heatmap
3. Di `README.md`, hapus baris `<!--` dan `-->` di sekitar kedua gambar.
4. Commit:
   ```powershell
   git add docs/images README.md
   git commit -m "docs: add screenshots to README"
   git push
   ```