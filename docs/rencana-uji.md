# Rencana Pengujian Rutin

## 1. Tujuan

1. Memastikan aturan streak sesuai PRD (F4), termasuk kasus sulit: hari tidak terjadwal, pergantian bulan dan tahun, tahun kabisat, dan check-in yang dibatalkan.
2. Memastikan setiap route utama berjalan benar dari request sampai HTML, termasuk penolakan akses ke data pengguna lain.
3. Mencegah regresi: semua test berjalan otomatis di setiap `git push` (GitHub Actions).

## 2. Strategi dan Tingkatan Test

```mermaid
flowchart TB
    E2E["Skenario end-to-end<br/>1 test · journey_test.rs"]
    INT["Integration test<br/>80 test · folder tests/"]
    UNIT["Unit test<br/>103 test · modul test di src/"]
    MAN["Uji manual di browser<br/>checklist bagian 6"]
    UNIT --> INT --> E2E --> MAN
```

| Tingkat | Apa yang diuji | Alat | Kecepatan |
|---|---|---|---|
| Unit | Fungsi murni: streak, jadwal, heatmap, statistik, validasi form, konfigurasi | `#[test]` bawaan Rust | < 0,1 detik |
| Integration (database) | Query SQL ke SQLite sungguhan | `#[tokio::test]` + SQLite in-memory | < 0,1 detik per file |
| Integration (HTTP) | Request → router → handler → database → HTML | `tower::ServiceExt::oneshot`, tanpa membuka port | < 0,1 detik per file |
| End-to-end | Alur pengguna dari daftar sampai logout | `TestClient` dengan cookie jar | < 0,1 detik |
| Manual | Tampilan, HTMX tanpa reload, responsif | Browser | – |

**Isolasi:** setiap integration test membuat database SQLite **in-memory** baru yang kosong (mirip `RefreshDatabase` di Laravel), jadi test tidak saling mengganggu dan bisa berjalan paralel.

**Tanggal deterministik:** fungsi domain menerima `today` sebagai parameter, bukan membaca jam sistem. Unit test memakai tanggal tetap (misalnya Jumat, 4 Desember 2026), sehingga hasilnya sama kapan pun test dijalankan.

## 3. Cara Menjalankan

```powershell
cargo test                       # semua test
cargo test --lib domain::streak  # hanya unit test streak
cargo test --test checkins_test  # satu file integration test
cargo fmt --check                # format kode
cargo clippy --all-targets -- -D warnings  # lint, peringatan dianggap error
```

## 4. Unit Test (117)

| Modul | Jumlah | Yang dicakup |
|---|---|---|
| `domain::streak` | 22 | Streak biasa, putus, hari tidak terjadwal, hari ini belum check-in, pergantian bulan dan tahun, 29 Februari, check-in dibatalkan (di tengah, hari ini, satu-satunya), check-in di masa depan atau hari tak terjadwal diabaikan |
| `domain::heatmap` | 10 | Grid minggu penuh mulai Senin, tepat 365 hari, status setiap sel, hitungan selesai/jatuh tempo, label bulan, rentang lintas tahun kabisat |
| `domain::stats` | 9 | Awal pelacakan, awal minggu lintas bulan dan tahun, persentase minggu ini, hari tak terjadwal, penjumlahan `Tally` |
| `domain::schedule` | 10 | Bitmask hari, label ("Setiap hari", "Hari kerja"), kode hari `mon`–`sun`, jadwal kosong ditolak |
| `domain::time` | 4 | Batas hari Asia/Jakarta (17.00 UTC = hari berikutnya), tahun baru 7 jam lebih awal, format tanggal Indonesia |
| `domain::habit` | 4 | Warna dan ikon yang diizinkan |
| `routes::habit_form` | 9 | Validasi form habit (nama, deskripsi, ikon, warna, hari) |
| `routes::auth` | 8 | Validasi registrasi, normalisasi email |
| `routes::export` | 5 | Urutan baris, escape koma dan kutip, BOM UTF-8, netralisasi rumus (*CSV injection*) |
| `routes::theme` | 3 | Path dari Referer (cegah *open redirect*), atribut cookie tema |
| `routes::view` | 4 | Persentase progres, tooltip heatmap |
| `config` | 4 | Nilai default, nilai tidak valid ditolak |
| `error` | 5 | Pemetaan error ke status HTTP (303, 401 + `HX-Redirect`, 404, 422, 500) |
| `auth::api_token` | 4 | Bentuk token `rutin_` + 64 hex, unik, hash SHA-256 deterministik, awalan tampilan, format rusak ditolak |
| `routes::tokens` | 2 | Validasi nama token, waktu ditampilkan dalam WIB |
| `api` (error, extract, schema, dokumen) | 8 | Error JSON + `WWW-Authenticate`, detail 500 disembunyikan, parsing header Bearer, `HabitRequest` memakai validasi form web, dokumen OpenAPI memuat semua endpoint dan skema bearer |
| `auth::password` | 4 | Hash argon2, verifikasi benar/salah, hash rusak |
| `healthcheck` | 2 | Alamat `0.0.0.0` dihubungi lewat `127.0.0.1` |

## 5. Integration Test (95)

| File | Jumlah | Skenario utama |
|---|---|---|
| `db_test.rs` | 17 | CRUD user/habit/check-in, email tidak peka huruf besar, check-in unik per hari, hapus habit menghapus check-in (cascade), pengguna tidak bisa menyentuh habit orang lain |
| `auth_test.rs` | 11 | Daftar, login, logout, password tersimpan sebagai argon2, pesan error sama untuk email tak dikenal dan password salah, HTML di nama di-escape (anti XSS) |
| `habits_test.rs` | 11 | Tambah/ubah/hapus habit, flash sekali tampil, validasi 422 dengan isian tetap, habit orang lain 404, dashboard hanya habit terjadwal hari ini |
| `checkins_test.rs` | 9 | Check-in HTMX membalas potongan HTML + OOB, idempoten, batal, form biasa redirect, tolak hari tak terjadwal (422) dan habit orang lain (404), tamu HTMX mendapat `HX-Redirect` |
| `stats_test.rs` | 8 | Halaman detail, status sel heatmap, 365 hari, tingkat keberhasilan, statistik dashboard diperbarui OOB |
| `export_test.rs` | 6 | Header unduhan (`Content-Type`, `Content-Disposition`, `no-store`), isi dan urutan, hanya data sendiri, rumus dinetralkan, tamu ditolak |
| `theme_test.rs` | 6 | Cookie tema diset dan kembali ke halaman asal, nilai tak dikenal 422, Referer asing diarahkan aman, flag `Secure`, script dan pilihan tema ada di halaman |
| `api_test.rs` | 15 | Tanpa token/token salah/dicabut → 401, cookie session saja tidak cukup, CRUD habit + `Location`, validasi per field, JSON rusak 400/415, data pengguna lain 404, check-in hari ini idempoten, hari tak terjadwal 422, `/api/openapi.json` dan `/api/docs`, halaman token (tampil sekali, `no-store`, batas 10, cabut, milik orang lain 404) |
| `security_test.rs` | 5 | Cookie `HttpOnly` + `SameSite=Lax`, `Secure` mengikuti konfigurasi, id session berganti saat login, cookie lama mati setelah logout, cookie palsu ditolak |
| `health_test.rs` | 3 | `/health` 200 JSON, tamu diarahkan ke login, 404 |
| `healthcheck_test.rs` | 3 | Perintah `rutin healthcheck` terhadap server sungguhan: sehat, tidak ada server, server membalas 500 |
| `journey_test.rs` | 1 | Daftar → buat habit → check-in → detail → logout |

## 6. Pemetaan ke Kriteria Sukses PRD

| Kriteria (PRD bagian 8) | Bukti |
|---|---|
| Unit test streak: biasa, putus, tak terjadwal, bulan/tahun, dibatalkan | `domain::streak` (22 test) |
| Integration test route utama | `auth_test`, `habits_test`, `checkins_test`, `stats_test` |
| `fmt` dan `clippy` bersih | Dijalankan di CI (`.github/workflows/ci.yml`) |
| Pengguna data terisolasi | `other_users_habits_are_invisible` (API), `users_cannot_touch_other_users_habits`, `other_users_habits_return_404`, `cannot_check_in_other_users_habit`, `detail_page_is_private` |
| Tidak ada `unwrap()` di kode produksi | Lint `clippy::unwrap_used = "warn"` + `-D warnings` di CI (test boleh lewat `clippy.toml`) |

## 7. Checklist Uji Manual

Dilakukan sebelum rilis, di browser desktop dan lebar layar ponsel (375 px).

| No | Langkah | Hasil yang diharapkan |
|---|---|---|
| M1 | Daftar akun baru | Langsung masuk dashboard kosong "Belum ada habit" |
| M2 | Buat habit tanpa nama | Pesan error di bawah field, isian lain tetap |
| M3 | Buat habit "Sen, Rab, Jum" | Muncul di daftar dengan label "Sen, Rab, Jum" |
| M4 | Klik centang di dashboard | Baris berubah tanpa reload, 🔥 naik, bar progres dan statistik ikut berubah |
| M5 | Klik centang lagi | Check-in batal, angka kembali |
| M6 | Buka detail habit | Heatmap 365 hari, kotak hari ini bergaris atau berwarna, tooltip tanggal berbahasa Indonesia |
| M7 | Matikan JavaScript, klik centang | Form tetap terkirim, halaman dimuat ulang dengan status benar |
| M8 | Logout lalu tekan tombol Back | Tetap diarahkan ke login saat berinteraksi |
| M10 | Pilih 🌙 lalu muat ulang halaman | Halaman langsung gelap tanpa kedipan putih; pilihan tetap setelah pindah halaman |
| M11 | Buat token di `/settings/tokens`, coba di `/api/docs` (tombol Authorize) | Token tampil sekali; `GET /api/v1/habits` membalas 200 berisi habit sendiri; setelah token dicabut membalas 401 |
| M9 | Tampilan 375 px | Tidak ada elemen terpotong; heatmap bisa digeser, otomatis menampilkan minggu terbaru |

## 8. Di Luar Cakupan

- Uji beban (load test). Target performa PRD diukur manual dari log `tower_http`.
- Uji lintas browser otomatis (Playwright/Selenium). Diganti checklist manual karena antarmuka sederhana.
- Uji pergantian hari secara real time. Diganti unit test dengan tanggal tetap di `domain::time` dan `domain::streak`.
