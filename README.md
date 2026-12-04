# Rutin

[![CI](https://github.com/muhamadivan1/rutin/actions/workflows/ci.yml/badge.svg)](https://github.com/muhamadivan1/rutin/actions/workflows/ci.yml)

**Habit tracker dengan streak**, dibangun dengan Rust. Tandai kebiasaan harian dalam satu klik, lihat streak bertambah, dan pantau riwayat setahun dalam heatmap ala GitHub.

> Demo: _segera hadir_ (Render paket gratis: data demo bisa ter-reset, kunjungan pertama bisa lambat ±1 menit)

<!-- Hapus tanda komentar setelah file gambar ditambahkan (lihat docs/PANDUAN_GITHUB.md bagian 7)
![Dashboard Rutin](docs/images/dashboard.png)
-->

## Fitur

- **Akun pengguna**: daftar, login, logout. Password di-hash dengan argon2, session disimpan di database dengan cookie `HttpOnly`.
- **Kelola habit**: nama, deskripsi, ikon emoji, warna, dan jadwal (setiap hari atau hari tertentu, misalnya Sen/Rab/Jum).
- **Check-in satu klik** dengan HTMX: halaman tidak reload, klik lagi untuk membatalkan.
- **Streak yang adil**:
  - hari yang tidak terjadwal tidak memutus streak;
  - hari ini yang belum di-check-in belum dianggap putus sampai hari berganti;
  - batas hari mengikuti zona waktu Asia/Jakarta.
- **Heatmap 365 hari** per habit, dengan tooltip tanggal berbahasa Indonesia.
- **Ekspor CSV** seluruh riwayat check-in (aman dari *CSV injection*, terbaca benar di Excel).
- **Dashboard**: habit hari ini, progres hari ini, persentase minggu ini, total check-in, dan streak terbaik.
- **Mode gelap**: terang, gelap, atau ikuti sistem; tanpa kedipan putih saat halaman dimuat.
- **REST API + OpenAPI**: akses data dari skrip atau aplikasi lain dengan token Bearer, lengkap dengan Swagger UI di `/api/docs`.
- Tetap berfungsi **tanpa JavaScript** (progressive enhancement).

<!--
![Detail habit dengan heatmap](docs/images/detail-habit.png)
-->

## Teknologi

| Bagian | Teknologi |
|---|---|
| Bahasa | Rust (edition 2024) |
| Web | Axum 0.8, Tokio, tower-http |
| Database | SQLite + SQLx (migration tertanam di binary) |
| Tampilan | Askama (template dicek saat compile), HTMX, Tailwind CSS |
| Auth | tower-sessions (store SQLite), argon2; token API di-hash SHA-256 |
| API | JSON (serde), dokumen OpenAPI 3.1 dari kode (utoipa), Swagger UI |
| Waktu | chrono, chrono-tz |
| Error | thiserror, anyhow |
| Deploy | Docker multi-stage, docker compose, GitHub Actions |

## Arsitektur

```mermaid
flowchart LR
    B["Browser<br/>HTML + HTMX"] -- "GET halaman<br/>POST check-in" --> R["routes/<br/>handler Axum"]
    R --> D["domain/<br/>streak, jadwal,<br/>heatmap, statistik"]
    R --> DB["db/<br/>query SQLx"]
    R --> T["templates/<br/>Askama"]
    T -- "HTML penuh atau potongan" --> B
    DB --> S[("SQLite")]
```

Logika streak, heatmap, dan statistik ada di `src/domain/`: fungsi murni tanpa database dan HTTP, sehingga mudah dites. Penjelasan lengkap ada di [docs/arsitektur.md](docs/arsitektur.md).

## Menjalankan

### Dengan Cargo

Butuh [Rust](https://rustup.rs) versi 1.88 atau lebih baru (kode memakai *let chains*).

```bash
git clone https://github.com/muhamadivan1/rutin.git
cd rutin
cp .env.example .env      # PowerShell: Copy-Item .env.example .env
cargo run
```

Buka http://127.0.0.1:3000. Database `rutin.db` dan tabelnya dibuat otomatis saat pertama kali jalan.

### Dengan Docker

```bash
docker compose up -d --build
```

Buka http://localhost:3000. Data tersimpan di volume `rutin-data`.

### Konfigurasi

| Variabel | Default | Keterangan |
|---|---|---|
| `APP_HOST` | `127.0.0.1` | Alamat server (`0.0.0.0` di Docker) |
| `APP_PORT` | `3000` | Port server |
| `DATABASE_URL` | `sqlite://rutin.db` | Lokasi file SQLite |
| `SESSION_SECURE` | `false` | Wajib `true` jika diakses lewat HTTPS |
| `RUST_LOG` | `rutin=debug,tower_http=info` | Level log |

## REST API

1. Login, buka **Habit → 🔑 API** (`/settings/tokens`), lalu buat token. Token hanya tampil sekali.
2. Kirim token di header `Authorization`:

```bash
curl -H "Authorization: Bearer rutin_..." http://127.0.0.1:3000/api/v1/habits
```

| Method | URL | Fungsi |
|---|---|---|
| GET | `/api/v1/me` | Pemilik token |
| GET | `/api/v1/stats` | Ringkasan seperti di dashboard |
| GET, POST | `/api/v1/habits` | Daftar habit, buat habit (201 + `Location`) |
| GET, PUT, DELETE | `/api/v1/habits/{id}` | Detail, ganti, hapus (204) |
| GET | `/api/v1/habits/{id}/checkins` | Riwayat tanggal check-in |
| PUT, DELETE | `/api/v1/habits/{id}/checkins/today` | Check-in / batalkan hari ini (idempoten) |

Dokumentasi interaktif: `/api/docs`. Dokumen mentahnya: `/api/openapi.json`. Semua error berbentuk `{"error": {"code", "message", "fields"?}}`.

## Pengujian

```bash
cargo test                                   # 212 test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

- **117 unit test**, termasuk 22 test untuk aturan streak: hari tidak terjadwal, pergantian bulan dan tahun, 29 Februari, dan check-in yang dibatalkan.
- **95 integration test** memakai SQLite in-memory: auth, CRUD habit, check-in HTMX, heatmap, ekspor CSV, tema, REST API dan token, keamanan session, dan satu skenario end-to-end.

Semuanya dijalankan otomatis oleh GitHub Actions di setiap push, termasuk build image Docker dan pemeriksaan healthcheck container. Detail ada di [docs/rencana-uji.md](docs/rencana-uji.md).

## Struktur Proyek

```
src/
├── main.rs          # entry point, graceful shutdown, perintah healthcheck
├── routes/          # handler HTTP dan view model
├── api/             # REST API JSON, extractor token, dokumen OpenAPI
├── domain/          # logika murni: streak, jadwal, heatmap, statistik, zona waktu
├── db/              # query SQLx
├── auth/            # hash password, token API, extractor pengguna login
├── error.rs         # error → response HTTP
└── config.rs        # konfigurasi dari environment
templates/           # template Askama
migrations/          # skema database
tests/               # integration test
docs/                # PRD, UML, ERD, BPMN, arsitektur, rencana uji
```

## Dokumentasi

| Dokumen | Isi |
|---|---|
| [PRD](docs/PRD.md) | Masalah, tujuan, fitur, aturan streak, kriteria sukses |
| [Arsitektur](docs/arsitektur.md) | Lapisan, alur request, keputusan arsitektur, deployment |
| [UML](docs/uml.md) | Use case, class, sequence check-in dan streak, activity |
| [BPMN](docs/bpmn.md) | Proses membuat habit sampai check-in |
| [ERD](docs/erd.md) | Skema database dan alasannya |
| [Rencana uji](docs/rencana-uji.md) | Strategi, daftar test, checklist manual |
| [Panduan GitHub](docs/PANDUAN_GITHUB.md) | Dari `git init` sampai `git push`, urutan commit |
| [Deploy](docs/deploy.md) | Deploy gratis ke Render |

## Rencana Berikutnya

Pengingat lewat bot Telegram.
