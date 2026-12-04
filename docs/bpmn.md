# BPMN: Dari Membuat Habit sampai Check-in

Proses bisnis utama Rutin: pengguna membuat habit, lalu setiap hari terjadwal menandainya selesai.

Mermaid belum mendukung BPMN, jadi notasinya diadaptasi dengan flowchart:

| Simbol BPMN | Di diagram ini |
|---|---|
| Start event | `((Mulai))` lingkaran |
| End event | `(((Selesai)))` lingkaran tebal |
| Task | kotak |
| Exclusive gateway (XOR) | belah ketupat `{...}` |
| Timer event | `>⏰ ...]` bendera |
| Pool / lane | `subgraph` per peran |
| Message flow | garis putus-putus |

## 1. Proses A: Membuat Habit

```mermaid
flowchart TB
    subgraph P["Pengguna"]
        S((Mulai)) --> P1[Buka halaman Habit baru]
        P1 --> P2[Isi nama, ikon, warna, frekuensi]
        P2 --> P3[Kirim form]
        PF[Perbaiki isian]
    end

    subgraph SV["Server Rutin"]
        V1{Data valid?}
        V2[Simpan habit milik pengguna]
        V3[Flash 'habit dibuat',<br/>redirect ke daftar habit]
        V4[Tampilkan ulang form<br/>422 + pesan error, isian tetap]
    end

    subgraph DB["SQLite"]
        D1[(habits)]
    end

    P3 -.->|POST /habits| V1
    V1 -- Ya --> V2
    V1 -- Tidak --> V4
    V4 -.-> PF --> P3
    V2 --> D1
    V2 --> V3
    V3 -.-> E(((Habit siap<br/>dilacak)))
```

## 2. Proses B: Check-in Harian

Dimulai setiap kali hari terjadwal habit tiba (timer event pukul 00.00 WIB).

```mermaid
flowchart TB
    subgraph P["Pengguna"]
        TM>⏰ Hari terjadwal tiba<br/>00.00 WIB] --> P1[Buka dashboard Hari ini]
        P1 --> P2[Klik centang]
        P3{Salah centang?}
        P3 -- Ya --> P4[Klik lagi untuk membatalkan]
        P3 -- Tidak --> E(((Selesai untuk hari ini)))
    end

    subgraph SV["Server Rutin"]
        C1{Habit milik pengguna<br/>dan terjadwal hari ini?}
        C2[Simpan / hapus check-in<br/>idempoten]
        C3[Hitung ulang streak,<br/>progres, statistik]
        C4[Kirim potongan HTML]
        CX[Tolak: 404 / 422]
    end

    subgraph DB["SQLite"]
        D2[(checkins)]
    end

    P2 -.->|POST /habits/id/checkin| C1
    P4 -.->|POST /habits/id/checkin/undo| C1
    C1 -- Ya --> C2
    C1 -- Tidak --> CX
    C2 --> D2
    C2 --> C3 --> C4
    C4 -.->|baris + progres + statistik,<br/>tanpa reload| P3
```

Jika hari terjadwal berlalu tanpa check-in, hari itu tercatat **terlewat** di heatmap dan streak kembali ke 0 (lihat bagian 4).

## 3. Aturan Bisnis di Setiap Gateway

| Gateway | Kondisi | Jika tidak terpenuhi |
|---|---|---|
| Data valid? | Nama 1–80 karakter, deskripsi ≤ 500, ikon dan warna dari daftar, minimal satu hari jika frekuensi "hari tertentu" | Form ditampilkan ulang (HTTP 422) dengan pesan per field |
| Milik pengguna? | `habits.user_id` = pengguna yang login | HTTP 404 (tidak membocorkan bahwa habit itu ada) |
| Terjadwal hari ini? | Bit hari ini (WIB) menyala di `schedule_days` | HTTP 422 |
| Salah centang? | Pengguna boleh membatalkan check-in **hari ini** kapan saja sebelum pergantian hari | – |

## 4. Event Waktu

- **Pergantian hari** terjadi pukul 00.00 WIB (Asia/Jakarta), bukan UTC. Contoh: pukul 17.00 UTC sudah dihitung hari berikutnya.
- Hari terjadwal yang lewat tanpa check-in menjadi **terlewat** dan memutus streak saat hari berganti. Selama hari belum berganti, streak **belum putus**.
- Hari yang tidak terjadwal tidak memicu apa pun: tombol centang tidak muncul dan streak tidak terpengaruh.
