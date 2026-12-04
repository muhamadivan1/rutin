# Desain Database (ERD)

Database: **SQLite**, dikelola dengan migration SQLx di folder [`migrations/`](../migrations).
Migration dijalankan otomatis saat aplikasi start (`src/db/mod.rs`).

## 1. Diagram Relasi

```mermaid
erDiagram
    users ||--o{ habits : "memiliki"
    habits ||--o{ checkins : "dicatat"
    users ||--o{ api_tokens : "memiliki"

    users {
        INTEGER id PK
        TEXT email UK "COLLATE NOCASE"
        TEXT display_name
        TEXT password_hash "argon2"
        TEXT created_at "RFC 3339, UTC"
    }

    habits {
        INTEGER id PK
        INTEGER user_id FK "ON DELETE CASCADE"
        TEXT name "1-80 karakter"
        TEXT description "NULL boleh, maks 500"
        TEXT icon "emoji"
        TEXT color "green, blue, purple, orange, red, gray"
        INTEGER schedule_days "bitmask 1-127"
        TEXT created_at "RFC 3339, UTC"
        TEXT updated_at "RFC 3339, UTC"
    }

    checkins {
        INTEGER id PK
        INTEGER habit_id FK "ON DELETE CASCADE"
        TEXT checked_on "YYYY-MM-DD, WIB"
        TEXT created_at "RFC 3339, UTC"
    }

    api_tokens {
        INTEGER id PK
        INTEGER user_id FK "ON DELETE CASCADE"
        TEXT name "1-50 karakter"
        TEXT token_hash UK "SHA-256 hex"
        TEXT prefix "rutin_ + 6 karakter"
        TEXT created_at "RFC 3339, UTC"
        TEXT last_used_at "NULL jika belum dipakai"
    }
```

Tabel sesi login (`tower_sessions`) ditambahkan di Tahap 3 dan dikelola otomatis oleh library `tower-sessions`.

## 2. Penjelasan Tabel

### `users`
| Kolom | Tipe | Keterangan |
|---|---|---|
| `id` | INTEGER PK | Auto increment |
| `email` | TEXT UNIQUE | `COLLATE NOCASE` sehingga `Ivan@Mail.com` = `ivan@mail.com` |
| `display_name` | TEXT | Nama yang ditampilkan di dashboard |
| `password_hash` | TEXT | Hash argon2 (format PHC, sudah termasuk salt). Password asli tidak pernah disimpan |
| `created_at` | TEXT | Waktu UTC |

### `habits`
| Kolom | Tipe | Keterangan |
|---|---|---|
| `id` | INTEGER PK | |
| `user_id` | INTEGER FK → `users.id` | Habit ikut terhapus jika pengguna dihapus |
| `name` | TEXT | `CHECK` panjang 1–80 karakter |
| `description` | TEXT NULL | Opsional, maksimal 500 karakter |
| `icon` | TEXT | Satu emoji |
| `color` | TEXT | Nilai dari enum `HabitColor` (`src/domain/habit.rs`) |
| `schedule_days` | INTEGER | Bitmask hari, lihat bagian 3 |
| `created_at`, `updated_at` | TEXT | Waktu UTC |

Index: `idx_habits_user_id` untuk mempercepat "semua habit milik pengguna X".

### `checkins`
| Kolom | Tipe | Keterangan |
|---|---|---|
| `id` | INTEGER PK | |
| `habit_id` | INTEGER FK → `habits.id` | Check-in ikut terhapus jika habit dihapus |
| `checked_on` | TEXT | Tanggal **lokal Asia/Jakarta** (`YYYY-MM-DD`) |
| `created_at` | TEXT | Waktu UTC saat tombol diklik |

Constraint `UNIQUE (habit_id, checked_on)`: satu habit maksimal satu check-in per hari. Constraint ini sekaligus menjadi index untuk query berdasarkan `habit_id`.

### `api_tokens` (Tahap 11)
| Kolom | Tipe | Keterangan |
|---|---|---|
| `id` | INTEGER PK | |
| `user_id` | INTEGER FK → `users.id` | Token ikut terhapus jika pengguna dihapus |
| `name` | TEXT | Label dari pengguna, `CHECK` 1–50 karakter |
| `token_hash` | TEXT UNIQUE | SHA-256 dari token. Token asli tidak pernah disimpan |
| `prefix` | TEXT | Awal token (`rutin_3f9a1c`) supaya pengguna bisa mengenali tokennya |
| `created_at` | TEXT | Waktu UTC |
| `last_used_at` | TEXT NULL | Diperbarui setiap request API yang berhasil |

Index: `idx_api_tokens_user_id`. Token berisi 32 byte acak, jadi SHA-256 (cepat) sudah cukup; argon2 yang sengaja lambat hanya perlu untuk password buatan manusia. Maksimal 10 token per pengguna (dibatasi di aplikasi).

## 3. Bitmask `schedule_days`
| Hari | Sen | Sel | Rab | Kam | Jum | Sab | Min |
|---|---|---|---|---|---|---|---|
| Bit | 0 | 1 | 2 | 3 | 4 | 5 | 6 |
| Nilai | 1 | 2 | 4 | 8 | 16 | 32 | 64 |

| Jadwal | Perhitungan | `schedule_days` |
|---|---|---|
| Setiap hari | 1+2+4+8+16+32+64 | 127 |
| Sen, Rab, Jum | 1+4+16 | 21 |
| Akhir pekan | 32+64 | 96 |

Contoh query "habit yang terjadwal hari Rabu": `WHERE schedule_days & 4 != 0`.

## 4. Keputusan Desain

| Keputusan | Alasan |
|---|---|
| Membatalkan check-in = `DELETE` baris | Data sederhana; tidak ada baris "dibatalkan" yang harus difilter di setiap query |
| `checked_on` berupa tanggal lokal, bukan timestamp | Batas hari WIB sudah ditentukan saat menyimpan, query per tanggal jadi sederhana |
| Timestamp disimpan dalam UTC | Standar umum; dikonversi ke WIB hanya saat ditampilkan |
| `color` tanpa `CHECK` di database | Menambah warna baru cukup mengubah enum Rust. Mengubah `CHECK` di SQLite butuh membuat ulang tabel. Nilai tetap divalidasi saat dibaca (`TryFrom<HabitRow>`) |
| Kepemilikan dicek di SQL (`WHERE id = ? AND user_id = ?`) | Pengguna tidak bisa mengakses habit orang lain walaupun menebak id |
| `ON DELETE CASCADE` + `PRAGMA foreign_keys = ON` | Data turunan ikut terhapus otomatis. SQLite mematikan foreign key secara default, jadi diaktifkan di `db::connect` |
