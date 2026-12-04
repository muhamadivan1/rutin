# Deploy ke Render (Gratis)

Rutin di-deploy sebagai container Docker di [Render](https://render.com) memakai paket **Free**: tanpa kartu kredit, cukup login dengan akun GitHub.

## Keterbatasan Paket Free

| Keterbatasan | Dampak untuk Rutin | Cukup untuk demo? |
|---|---|---|
| Tidak ada disk persisten | File SQLite hilang setiap deploy ulang atau restart; semua akun dan habit di demo terhapus | Ya, pengunjung cukup daftar akun baru |
| Tidur setelah 15 menit tanpa pengunjung | Kunjungan pertama setelah tidur butuh sekitar 30–60 detik | Ya |
| 512 MB RAM, CPU kecil | Binary Rust hanya butuh beberapa MB | Ya |
| Build lambat | Build pertama sekitar 5–10 menit (mengompilasi semua dependensi) | Ya, hanya saat deploy |

Untuk data yang permanen, pilih paket berbayar Render dengan **Persistent Disk** yang di-mount ke `/data`, atau platform lain yang mendukung volume (misalnya Fly.io). Kode tidak perlu diubah.

## Langkah Deploy (sekali saja)

1. Pastikan semua perubahan sudah di-push ke GitHub dan CI di tab **Actions** berwarna hijau.
2. Buka https://dashboard.render.com dan pilih **Sign in with GitHub**.
3. Klik **New +** → **Blueprint**.
4. Hubungkan akun GitHub bila diminta, lalu pilih repository `rutin`.
5. Render membaca file [`render.yaml`](../render.yaml) dan menampilkan satu service bernama `rutin` dengan paket Free. Klik **Apply** (atau **Deploy Blueprint**).
6. Tunggu sampai log build selesai dan status berubah menjadi **Live**. Build pertama memakan waktu beberapa menit.
7. Alamat demo tampil di bagian atas halaman service, misalnya `https://rutin-xxxx.onrender.com`.
8. Coba buka `https://<alamat-anda>/health`. Hasilnya harus berupa `{"status":"ok",...}`.
9. Tulis alamat itu di `README.md` (baris "Demo"), lalu commit dan push.

## Setelah Itu

- Setiap `git push` ke `main` otomatis memicu deploy ulang (`autoDeploy: true`).
- Log aplikasi ada di menu **Logs** service `rutin`.
- Mengubah environment variable: menu **Environment**. Perubahan memicu deploy ulang.

## Konfigurasi yang Dipakai

| Variabel | Nilai | Alasan |
|---|---|---|
| `APP_PORT` | `10000` | Port default yang diteruskan Render ke container |
| `APP_HOST` | `0.0.0.0` (dari Dockerfile) | Supaya bisa diakses dari luar container |
| `DATABASE_URL` | `sqlite:///data/rutin.db` (dari Dockerfile) | Lokasi file SQLite di dalam container |
| `SESSION_SECURE` | `true` | Render selalu HTTPS, cookie session hanya lewat koneksi aman |
| `RUST_LOG` | `rutin=info,tower_http=info` | Log secukupnya |

Render memeriksa `GET /health` secara berkala (`healthCheckPath`). Jika gagal, Render tidak mengalihkan trafik ke versi baru, jadi deploy yang rusak tidak menggantikan versi yang masih berjalan.

## Menjalankan Image yang Sama di Komputer Sendiri

Butuh Docker Desktop:

```powershell
docker compose up -d --build
```

Buka http://localhost:3000.
