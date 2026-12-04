# Diagram UML Rutin

Semua diagram ditulis dengan [Mermaid](https://mermaid.js.org) sehingga langsung tampil di GitHub dan mudah diperbarui bersama kode.

Daftar isi:
1. [Use case](#1-use-case-diagram)
2. [Class diagram](#2-class-diagram)
3. [Sequence diagram: check-in](#3-sequence-diagram-check-in-htmx)
4. [Sequence diagram: perhitungan streak saat membuka dashboard](#4-sequence-diagram-perhitungan-streak-di-dashboard)
5. [Activity diagram: check-in](#5-activity-diagram-check-in)
6. [Activity diagram: algoritma streak](#6-activity-diagram-algoritma-streak)

---

## 1. Use Case Diagram

Mermaid belum punya notasi use case resmi, jadi aktor digambar sebagai node bulat dan use case sebagai node lonjong di dalam batas sistem.

```mermaid
flowchart LR
    Tamu((Tamu))
    Pengguna((Pengguna<br/>terdaftar))
    Ops((Platform<br/>deploy))

    subgraph Sistem["Sistem Rutin"]
        UC1([Daftar akun])
        UC2([Login])
        UC3([Logout])
        UC4([Kelola habit<br/>tambah, ubah, hapus])
        UC5([Lihat dashboard hari ini])
        UC6([Check-in habit])
        UC7([Batalkan check-in])
        UC8([Lihat detail habit<br/>dan heatmap 365 hari])
        UC9([Hitung streak<br/>dan statistik])
        UC10([Health check])
    end

    Tamu --> UC1
    Tamu --> UC2
    Pengguna --> UC3
    Pengguna --> UC4
    Pengguna --> UC5
    Pengguna --> UC6
    Pengguna --> UC7
    Pengguna --> UC8
    Ops --> UC10

    UC5 -. "«include»" .-> UC9
    UC6 -. "«include»" .-> UC9
    UC7 -. "«include»" .-> UC9
    UC8 -. "«include»" .-> UC9
```

| Use case | Aktor | Prasyarat | Hasil |
|---|---|---|---|
| Daftar akun | Tamu | Email belum terdaftar | Akun dibuat, langsung login |
| Login | Tamu | Akun ada | Session baru (id session diganti) |
| Logout | Pengguna | Sudah login | Session dihapus di server |
| Kelola habit | Pengguna | Sudah login | Habit milik pengguna tersimpan, berubah, atau terhapus beserta check-in-nya |
| Lihat dashboard | Pengguna | Sudah login | Habit terjadwal hari ini, progres, statistik minggu ini |
| Check-in / batalkan | Pengguna | Habit miliknya dan terjadwal hari ini | Baris habit, progres, dan statistik diperbarui tanpa reload |
| Lihat detail habit | Pengguna | Habit miliknya | Streak, total check-in, tingkat keberhasilan, heatmap |
| Health check | Platform deploy | – | `200 OK` jika server dan database sehat |

---

## 2. Class Diagram

Rust tidak punya class. Yang digambar di sini adalah `struct` dan `enum` beserta fungsi (`impl`) utamanya. Panah menunjukkan "memakai" atau "berisi".

```mermaid
classDiagram
    direction LR

    class AppState {
        +SqlitePool db
        +bool secure_cookies
    }
    class Config {
        +IpAddr host
        +u16 port
        +String database_url
        +bool session_secure
        +from_env() Result~Config~
        +addr() SocketAddr
    }

    class User {
        +i64 id
        +String email
        +String display_name
        +String password_hash
        +DateTime created_at
    }
    class Habit {
        +i64 id
        +i64 user_id
        +String name
        +Option~String~ description
        +String icon
        +HabitColor color
        +Schedule schedule
        +DateTime created_at
        +DateTime updated_at
    }
    class HabitColor {
        <<enum>>
        Green
        Blue
        Purple
        Orange
        Red
        Gray
        +solid_class() str
        +soft_class() str
    }
    class Schedule {
        -u8 bits
        +Schedule DAILY$
        +from_weekdays(days) Result~Schedule~
        +is_scheduled(date) bool
        +label() String
    }

    class Streaks {
        +u32 current
        +u32 longest
    }
    class streak {
        <<module>>
        +compute(schedule, dates, today) Streaks
    }
    class Tally {
        +u32 done
        +u32 due
        +percent() u32
    }
    class stats {
        <<module>>
        +tracking_start(created_on, dates) NaiveDate
        +week_completion(schedule, dates, start, today) Tally
    }
    class Heatmap {
        +Vec~Week~ weeks
        +u32 done
        +u32 due
    }
    class Week {
        +Vec~Cell~ days
        +Option~str~ month_label
    }
    class Cell {
        +NaiveDate date
        +CellState state
    }
    class CellState {
        <<enum>>
        Done
        Missed
        Pending
        Unscheduled
        Untracked
        Future
        Outside
    }

    class HabitView {
        +i64 id
        +String name
        +bool scheduled_today
        +bool done_today
        +u32 current_streak
        +u32 longest_streak
        +usize total_checkins
        +Tally week
        +build(habit, dates, today) HabitView
    }
    class TodayProgress {
        +usize done
        +usize total
        +usize percent
    }
    class DashboardStats {
        +Tally week
        +usize total_checkins
        +u32 best_streak
    }
    class AppError {
        <<enum>>
        NotFound
        Unauthorized
        Unprocessable
        Database
        Session
        Internal
        +into_response() Response
    }

    User "1" --> "*" Habit : memiliki
    Habit --> HabitColor
    Habit --> Schedule
    streak ..> Schedule
    streak ..> Streaks : menghasilkan
    stats ..> Tally : menghasilkan
    Heatmap *-- Week
    Week *-- Cell
    Cell --> CellState
    HabitView ..> Habit : dibangun dari
    HabitView ..> streak : memakai
    HabitView ..> stats : memakai
    HabitView --> Tally
    DashboardStats --> Tally
    DashboardStats ..> HabitView : dirangkum dari
    TodayProgress ..> HabitView : dirangkum dari
```

Pembagian lapisan:
- **`domain`** (`Schedule`, `Streaks`, `Tally`, `Heatmap`, `HabitColor`): logika murni, tanpa database dan HTTP.
- **`db`** (`User`, `Habit`): bentuk data dari database. `User` punya implementasi `Debug` manual supaya `password_hash` tidak pernah ikut tercetak di log.
- **`routes::view`** (`HabitView`, `TodayProgress`, `DashboardStats`, `HeatmapView`): bentuk data yang dibutuhkan template.

---

## 3. Sequence Diagram: Check-in (HTMX)

Pengguna menekan tombol centang di dashboard. Halaman tidak reload; tiga bagian halaman ditukar sekaligus.

```mermaid
sequenceDiagram
    autonumber
    actor U as Pengguna
    participant B as Browser + HTMX
    participant S as Session layer
    participant A as AuthUser extractor
    participant H as checkins::set_done
    participant DB as SQLite
    participant V as routes::view
    participant D as domain (streak, stats)
    participant T as Askama

    U->>B: klik tombol centang
    B->>S: POST /habits/7/checkin<br/>HX-Request: true + cookie
    S->>DB: muat session
    S->>A: request + session
    A->>DB: SELECT user WHERE id = ?
    alt belum login / session kedaluwarsa
        A-->>B: 401 + HX-Redirect: /login
        B->>U: pindah ke halaman login
    end
    A->>H: AuthUser(user)
    H->>DB: SELECT habit WHERE id = 7 AND user_id = ?
    alt bukan milik pengguna
        H-->>B: 404
    else tidak terjadwal hari ini (WIB)
        H-->>B: 422
    end
    H->>DB: INSERT checkin (habit, hari ini)<br/>ON CONFLICT DO NOTHING
    H->>V: load_habit_views(user, hari ini)
    V->>DB: semua habit + semua tanggal check-in (2 query)
    V->>D: streak::compute, stats::week_completion
    D-->>V: Streaks, Tally
    V-->>H: Vec HabitView
    H->>T: render baris habit + progres (oob) + statistik (oob)
    T-->>B: 200, potongan HTML
    B->>U: baris berubah centang, 🔥 naik,<br/>bar progres dan statistik ikut berubah
```

Pembatalan (`POST /habits/7/checkin/undo`) mengikuti alur yang sama, dengan `DELETE` menggantikan `INSERT`. Tanpa JavaScript, form terkirim biasa dan server membalas redirect `303` ke `/`.

---

## 4. Sequence Diagram: Perhitungan Streak di Dashboard

Streak **tidak disimpan** di database. Streak dihitung ulang dari tanggal check-in setiap kali halaman dibuka, jadi selalu konsisten dengan data (termasuk setelah check-in dibatalkan).

```mermaid
sequenceDiagram
    autonumber
    participant H as dashboard::show
    participant TM as domain::time
    participant DB as db (habits, checkins)
    participant V as HabitView::build
    participant ST as streak::compute
    participant SS as stats

    H->>TM: today()
    TM-->>H: tanggal hari ini di Asia/Jakarta
    H->>DB: list_for_user(user)
    DB-->>H: Vec Habit
    H->>DB: dates_for_user(user)
    DB-->>H: HashMap habit_id → BTreeSet tanggal
    loop setiap habit
        H->>V: build(habit, tanggal, hari ini)
        V->>ST: compute(jadwal, tanggal, hari ini)
        ST-->>V: current, longest
        V->>SS: tracking_start(dibuat, tanggal)
        V->>SS: week_completion(jadwal, tanggal, mulai, hari ini)
        SS-->>V: Tally minggu ini
        V-->>H: HabitView
    end
    H->>H: TodayProgress + DashboardStats dari semua HabitView
    H-->>H: render dashboard.html
```

Jumlah query tetap **dua**, berapa pun jumlah habitnya (menghindari masalah N+1).

---

## 5. Activity Diagram: Check-in

```mermaid
flowchart TD
    A([Mulai: pengguna klik centang]) --> B{Sudah login?}
    B -- Tidak --> B1[Arahkan ke /login] --> Z([Selesai])
    B -- Ya --> C{Habit milik pengguna?}
    C -- Tidak --> C1[404 Tidak ditemukan] --> Z
    C -- Ya --> D{Terjadwal hari ini<br/>menurut WIB?}
    D -- Tidak --> D1[422 Tidak terjadwal] --> Z
    D -- Ya --> E{Tombol yang ditekan?}
    E -- Tandai selesai --> F[INSERT check-in<br/>abaikan jika sudah ada]
    E -- Batalkan --> G[DELETE check-in hari ini]
    F --> H[Hitung ulang streak,<br/>progres, statistik]
    G --> H
    H --> I{Request dari HTMX?}
    I -- Ya --> J[Kirim potongan HTML:<br/>baris + progres + statistik]
    I -- Tidak --> K[Redirect 303 ke dashboard]
    J --> Z
    K --> Z
```

---

## 6. Activity Diagram: Algoritma Streak

Implementasi: [`src/domain/streak.rs`](../src/domain/streak.rs).

```mermaid
flowchart TD
    S([Mulai: jadwal, tanggal check-in, hari ini]) --> A{Ada check-in di hari<br/>terjadwal, ≤ hari ini?}
    A -- Tidak --> R0[current = 0, longest = 0] --> E([Selesai])
    A -- Ya --> B[run = 0, longest = 0<br/>tanggal = check-in terjadwal pertama]
    B --> C{tanggal ≤ hari ini?}
    C -- Tidak --> R[current = run] --> E
    C -- Ya --> D{tanggal terjadwal?}
    D -- Tidak --> N[lewati: tidak memutus,<br/>tidak menambah]
    D -- Ya --> F{Ada check-in?}
    F -- Ya --> G[run + 1<br/>longest = max longest, run]
    F -- Tidak --> H{tanggal < hari ini?}
    H -- Ya --> I[run = 0: streak putus]
    H -- Tidak --> J[hari ini belum check-in:<br/>belum putus]
    G --> N2[tanggal + 1 hari]
    N --> N2
    I --> N2
    J --> N2
    N2 --> C
```
