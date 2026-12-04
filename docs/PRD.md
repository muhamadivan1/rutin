# PRD: Rutin, Habit Tracker dengan Streak

| | |
|---|---|
| **Versi dokumen** | 0.1 (MVP) |
| **Status** | Disetujui untuk dibangun |
| **Pemilik** | Muhamad Ivan Fadilah |
| **Tanggal** | 3 Desember 2026 |

---

## 1. Latar Belakang Masalah

Banyak orang ingin membangun kebiasaan baru (olahraga, membaca, minum air, belajar), tetapi berhenti di minggu kedua atau ketiga. Penyebab yang paling sering adalah **tidak ada umpan balik yang terlihat**: progres kecil setiap hari tidak terasa, jadi motivasi cepat turun.

Aplikasi habit tracker yang ada umumnya:

- berbasis aplikasi mobile berbayar atau penuh iklan,
- menyimpan data di server pihak ketiga tanpa opsi self-hosted,
- menghitung streak dengan aturan kaku: habit yang hanya dijadwalkan Senin-Rabu-Jumat tetap dianggap "putus" di hari Selasa.

**Rutin** adalah habit tracker web yang ringan, bisa di-self-host dengan satu perintah Docker, dan menghitung streak sesuai jadwal masing-masing habit.

## 2. Tujuan

### Tujuan produk
1. Pengguna bisa mencatat penyelesaian habit harian dalam **satu klik**, tanpa reload halaman.
2. Pengguna melihat motivasi visual berupa **streak** dan **heatmap** riwayat setahun.
3. Aturan streak **adil**: hari yang tidak terjadwal tidak memutus streak.

### Tujuan pembelajaran dan portofolio
1. Menguasai dasar backend Rust: Axum, SQLx, async, error handling, testing.
2. Menunjukkan kemampuan merancang domain logic yang teruji (modul streak dengan unit test lengkap).
3. Menghasilkan aplikasi yang bisa dicoba langsung oleh rekruter lewat link demo.

## 3. Pengguna

| Persona | Deskripsi | Kebutuhan utama |
|---|---|---|
| **Pembangun kebiasaan** | Mahasiswa atau pekerja yang ingin konsisten olahraga, membaca, dll. | Check-in cepat, melihat streak naik |
| **Pengguna jadwal fleksibel** | Orang yang punya habit tidak harian (gym Sen/Rab/Jum) | Streak tidak putus di hari libur habit |
| **Rekruter / penguji** | Membuka link demo untuk menilai portofolio | Bisa daftar dan mencoba dalam 1 menit |

## 4. Fitur MVP

### F1. Autentikasi
- Registrasi dengan email, nama tampilan, dan password (minimal 8 karakter).
- Login dan logout.
- Password disimpan sebagai hash **argon2**, tidak pernah dalam teks asli.
- Sesi memakai cookie (`HttpOnly`, `SameSite=Lax`) yang disimpan di database.
- Halaman selain login/registrasi hanya bisa dibuka oleh pengguna yang sudah login.

### F2. Kelola habit (CRUD)
| Field | Aturan |
|---|---|
| Nama | Wajib, 1 sampai 80 karakter |
| Deskripsi | Opsional, maksimal 500 karakter |
| Ikon | Satu emoji, default ✅ |
| Warna | Pilihan dari palet tetap (misalnya hijau, biru, ungu, oranye, merah, abu) |
| Frekuensi | **Setiap hari** atau **hari tertentu** (minimal satu hari dipilih) |

- Pengguna hanya bisa melihat dan mengubah habit miliknya sendiri.
- Menghapus habit juga menghapus seluruh check-in habit tersebut (dengan konfirmasi).

### F3. Check-in harian
- Di dashboard, setiap habit yang terjadwal hari ini punya tombol centang.
- Klik sekali untuk menandai selesai, klik lagi untuk membatalkan.
- Memakai **HTMX**: hanya baris habit itu yang diperbarui, halaman tidak reload.
- Check-in hanya bisa untuk **hari ini** dan hanya jika habit **terjadwal** hari ini.
- Satu habit maksimal satu check-in per hari.

### F4. Perhitungan streak
- **Current streak**: jumlah hari terjadwal berturut-turut yang diselesaikan, dihitung mundur dari hari ini.
- **Longest streak**: streak terpanjang sepanjang riwayat habit.
- Hari yang **tidak terjadwal dilewati**, tidak memutus streak dan tidak menambah streak.
- Jika hari ini terjadwal tetapi **belum** check-in, streak **belum dianggap putus**. Penghitungan dimulai dari hari terjadwal sebelumnya.
- Batas hari mengikuti zona waktu **Asia/Jakarta** (WIB, UTC+7).
- Membatalkan check-in langsung memperbarui streak.

Contoh, habit terjadwal Senin, Rabu, Jumat:

| Hari | Sen | Sel | Rab | Kam | Jum | Sab | Min | Sen (hari ini) |
|---|---|---|---|---|---|---|---|---|
| Terjadwal | ✔ | – | ✔ | – | ✔ | – | – | ✔ |
| Check-in | ✅ | – | ✅ | – | ✅ | – | – | belum |

Current streak = **3**. Hari ini belum dihitung karena belum check-in, tetapi juga belum memutus streak.

### F5. Heatmap riwayat
- Grid ala kontribusi GitHub: 53 kolom (minggu) × 7 baris (hari), mencakup 365 hari terakhir.
- Warna sel: selesai (warna habit), terjadwal tapi tidak selesai (abu muda), tidak terjadwal (kosong), masa depan atau sebelum habit dibuat (transparan).
- Tooltip tanggal dan status saat kursor diarahkan.

### F6. Dashboard
- Daftar habit yang terjadwal hari ini, lengkap dengan tombol check-in dan current streak.
- **Persentase penyelesaian minggu ini** (Senin sampai hari ini): check-in ÷ jadwal yang sudah lewat atau jatuh hari ini.
- **Total check-in** sepanjang waktu.

## 5. Non-Goals (tidak dikerjakan di MVP)

- Aplikasi mobile native.
- Habit dengan target angka (misalnya "minum 8 gelas") atau beberapa kali per hari.
- Check-in mundur untuk hari kemarin.
- Fitur sosial (teman, leaderboard).
- Zona waktu per pengguna (MVP tetap Asia/Jakarta).
- Riwayat perubahan jadwal habit (lihat Keterbatasan).

Fitur lanjutan **setelah MVP**: ekspor CSV (Tahap 9, selesai), mode gelap (Tahap 10, selesai), REST API JSON + OpenAPI dengan token Bearer (Tahap 11, selesai), pengingat via bot Telegram (Tahap 12).

## 6. Keterbatasan yang Diketahui

- **Perubahan jadwal berlaku surut.** Streak dihitung memakai jadwal habit saat ini. Jika jadwal diubah dari "Sen/Rab/Jum" menjadi "setiap hari", hari Selasa dan Kamis di masa lalu ikut dianggap terjadwal sehingga streak bisa berubah. Ini disengaja agar skema tetap sederhana.
- **SQLite** cocok untuk satu server. Untuk banyak instance, perlu pindah ke PostgreSQL.

## 7. Kebutuhan Non-Fungsional

| Aspek | Target |
|---|---|
| Performa | Halaman dashboard dirender < 100 ms di server untuk 20 habit dan riwayat 1 tahun |
| Keamanan | Hash argon2, cookie `HttpOnly`, query berparameter (anti SQL injection), template auto-escape (anti XSS), pemeriksaan kepemilikan data |
| Keandalan | Tidak ada `unwrap()` di kode produksi; semua error tercatat di log |
| Portabilitas | Berjalan dengan `docker compose up` |
| Kualitas kode | `cargo fmt` dan `cargo clippy` bersih; unit test domain + integration test route |

## 8. Kriteria Sukses

1. Semua fitur F1 sampai F6 berjalan di link demo publik.
2. Unit test modul streak mencakup: streak biasa, streak putus, hari tidak terjadwal, pergantian bulan dan tahun, serta check-in yang dibatalkan, dan semuanya lulus.
3. Integration test untuk route utama (auth, CRUD habit, check-in) lulus.
4. `cargo fmt --check` dan `cargo clippy --all-targets -- -D warnings` lulus tanpa peringatan.
5. Pengguna baru bisa daftar, membuat habit, dan check-in pertama dalam waktu kurang dari 1 menit.
6. Dokumentasi di `docs/` lengkap (PRD, UML, arsitektur, BPMN, ERD, rencana pengujian).

## 9. Stack Teknologi

| Lapisan | Teknologi |
|---|---|
| Bahasa | Rust (edition 2024) |
| Web framework | Axum 0.8 + Tokio |
| Database | SQLite melalui SQLx (dengan migration) |
| Template | Askama |
| Interaktivitas | HTMX |
| Styling | Tailwind CSS (CDN) |
| Autentikasi | tower-sessions + argon2 |
| Waktu | chrono + chrono-tz (Asia/Jakarta) |
| Error | thiserror + anyhow |
| Deploy | Docker + docker-compose |
