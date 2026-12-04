# Arsitektur Sistem Rutin

## 1. Gambaran Umum

Rutin adalah aplikasi **monolit server-side rendering**. Server Rust merender HTML lengkap memakai template Askama. HTMX di browser mengirim request kecil (misalnya check-in) dan menukar sebagian halaman dengan potongan HTML dari server. Tidak ada SPA dan tidak ada build JavaScript. Sejak Tahap 11 ada juga REST API JSON (`/api/v1`) untuk skrip dan aplikasi lain, memakai token Bearer, bukan cookie.

```mermaid
flowchart LR
    subgraph Browser
        UI["Halaman HTML<br/>Tailwind CSS"]
        HX["HTMX"]
    end

    subgraph Server["Server Rutin (Rust / Axum)"]
        direction TB
        MW["Middleware<br/>trace, session, auth"]
        RT["routes/<br/>handler HTTP"]
        API["api/<br/>handler JSON + OpenAPI"]
        TPL["templates/<br/>Askama"]
        DOM["domain/<br/>streak, jadwal, statistik, heatmap"]
        DB["db/<br/>query SQLx"]
    end

    SQLITE[("SQLite<br/>users, habits,<br/>checkins, sessions,<br/>api_tokens")]
    CDN["CDN<br/>Tailwind, HTMX"]
    CLI["Skrip / aplikasi lain<br/>(curl, Shortcuts)"]

    UI -- "GET halaman" --> MW
    HX -- "POST check-in / undo" --> MW
    MW --> RT
    RT --> DB
    RT --> DOM
    RT --> TPL
    CLI -- "JSON + Bearer token" --> API
    API --> DB
    API --> DOM
    TPL -- "HTML penuh / potongan" --> UI
    DB --> SQLITE
    UI -. "unduh aset" .-> CDN
```

## 2. Lapisan dan Tanggung Jawab

| Lapisan | Folder | Tanggung jawab | Padanan di Laravel |
|---|---|---|---|
| Entry point | `src/main.rs` | Baca config, siapkan log, buka port, graceful shutdown | `public/index.php` + `bootstrap/app.php` |
| Router | `src/routes/mod.rs` | Daftar URL dan middleware | `routes/web.php` |
| API | `src/api/` | Endpoint JSON `/api/v1`, extractor token Bearer, error JSON, dokumen OpenAPI (utoipa) | `routes/api.php` + API Resource + Sanctum |
| Handler | `src/routes/*.rs` | Terima request, validasi, panggil db + domain, pilih template | Controller |
| Domain | `src/domain/` | Logika murni: streak, jadwal, statistik, heatmap. **Tanpa I/O**, mudah dites | Service class / Action |
| Akses data | `src/db/` | Query SQL ke SQLite | Model Eloquent / Repository |
| Auth | `src/auth/` | Hash password, token API, extractor pengguna login | `Hash` facade + middleware `auth` |
| Template | `templates/` | HTML dengan Askama (dicek saat compile) | Blade |
| Error | `src/error.rs` | Ubah error menjadi response HTTP | `Exceptions/Handler.php` |
| Config | `src/config.rs` | Baca `.env` menjadi struct bertipe | `config/*.php` + `env()` |

**Aturan dependensi:** `routes` dan `api` boleh memakai `db`, `domain`, `auth` (`api` juga memakai validasi form dan view model dari `routes`, supaya aturan web dan API selalu sama). `domain` **tidak boleh** memakai `db` atau Axum. Dengan begitu logika streak bisa dites cepat tanpa database.

```mermaid
flowchart TD
    routes --> db
    routes --> domain
    routes --> auth
    auth --> db
    db --> domain_types["domain (tipe data)"]
    domain -.->|tidak boleh| db
```

## 3. Alur Request Umum

```mermaid
sequenceDiagram
    autonumber
    participant B as Browser
    participant M as Middleware
    participant H as Handler
    participant D as db/
    participant L as domain/
    participant T as Template

    B->>M: HTTP request + cookie sesi
    M->>M: catat log, muat sesi
    M->>H: request + AuthUser
    H->>D: ambil data (SQL)
    D-->>H: struct Rust
    H->>L: hitung streak / statistik
    L-->>H: hasil
    H->>T: render
    T-->>B: HTML (penuh atau potongan HTMX)
```

## 4. Keputusan Arsitektur

| No | Keputusan | Alasan | Konsekuensi |
|---|---|---|---|
| ADR-1 | SSR + HTMX, bukan SPA | Satu bahasa (Rust), tanpa build JS, cocok untuk belajar backend | Interaksi kompleks di sisi klien terbatas |
| ADR-2 | SQLite | Nol konfigurasi, cukup satu file, mudah di-deploy | Hanya cocok untuk satu instance server |
| ADR-3 | `sqlx::query_as` (bukan macro `query!`) | Build tidak butuh database aktif, Dockerfile lebih sederhana | Kesalahan nama kolom baru ketahuan saat test, bukan saat compile |
| ADR-4 | Migration tertanam (`sqlx::migrate!`) dan dijalankan saat start | Tidak perlu memasang `sqlx-cli` di server | Migration harus selalu aman dijalankan ulang |
| ADR-5 | Tanggal check-in disimpan sebagai `DATE` lokal Asia/Jakarta | Batas hari jelas dan query per hari sederhana | Zona waktu per pengguna butuh migrasi data nanti |
| ADR-6 | Logika streak di modul murni `domain/streak.rs` | Bisa dites tanpa database atau HTTP | Handler wajib memuat data terlebih dahulu |
| ADR-7 | Jadwal disimpan sebagai bitmask 7 bit | Satu kolom, cek hari cukup dengan operasi bit | Kurang terbaca langsung di SQL, perlu helper |

## 5. Deployment

```mermaid
flowchart LR
    User((Pengguna)) -->|HTTPS| Proxy["Reverse proxy / platform<br/>(TLS)"]
    Proxy -->|HTTP :3000| App["Container rutin<br/>binary Rust"]
    App --> Vol[("Volume persisten<br/>/data/rutin.db")]
```

- Image Docker dibangun **multi-stage**: tahap build memakai image Rust, tahap akhir hanya berisi binary (template Askama dan migration sudah tertanam di dalam binary saat compile), sehingga ukurannya kecil.
- File SQLite disimpan di volume agar data tidak hilang saat container diganti.
- Pemeriksaan kesehatan: endpoint `GET /health` (ikut memeriksa database) dan perintah `rutin healthcheck` untuk `HEALTHCHECK` Docker, tanpa perlu `curl` di image.
- CI (`.github/workflows/ci.yml`): format, clippy, test, lalu build image dan menunggu container berstatus healthy.
- Demo di-deploy ke Render paket Free lewat [`render.yaml`](../render.yaml). Paket ini tidak punya disk persisten, jadi data demo bisa ter-reset. Langkahnya ada di [deploy.md](deploy.md).
