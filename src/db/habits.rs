//! Query tabel `habits`.
//!
//! Setiap query menyertakan `user_id` di klausa WHERE. Dengan begitu
//! pengguna tidak mungkin membaca atau mengubah habit milik orang lain,
//! meskipun menebak id-nya. Di Laravel biasanya memakai Policy atau
//! `$user->habits()->findOrFail($id)`.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, SqlitePool};

use crate::domain::habit::HabitColor;
use crate::domain::schedule::Schedule;

/// Habit dengan tipe yang sudah tervalidasi (`Schedule`, `HabitColor`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Habit {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub icon: String,
    pub color: HabitColor,
    pub schedule: Schedule,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Data yang diisi pengguna saat membuat atau mengubah habit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HabitInput {
    pub name: String,
    pub description: Option<String>,
    pub icon: String,
    pub color: HabitColor,
    pub schedule: Schedule,
}

/// Bentuk mentah satu baris tabel, persis seperti tipe di SQLite.
#[derive(FromRow)]
struct HabitRow {
    id: i64,
    user_id: i64,
    name: String,
    description: Option<String>,
    icon: String,
    color: String,
    schedule_days: i64,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

/// Mengubah baris mentah menjadi `Habit`. Bisa gagal jika isi database
/// rusak (misalnya warna yang tidak dikenal), jadi memakai `TryFrom`.
impl TryFrom<HabitRow> for Habit {
    type Error = sqlx::Error;

    fn try_from(row: HabitRow) -> Result<Self, Self::Error> {
        let schedule = u8::try_from(row.schedule_days)
            .ok()
            .and_then(|bits| Schedule::from_bits(bits).ok())
            .ok_or_else(|| {
                decode_error(format!("schedule_days tidak valid: {}", row.schedule_days))
            })?;

        let color = row
            .color
            .parse::<HabitColor>()
            .map_err(|err| decode_error(err.to_string()))?;

        Ok(Habit {
            id: row.id,
            user_id: row.user_id,
            name: row.name,
            description: row.description,
            icon: row.icon,
            color,
            schedule,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

fn decode_error(message: String) -> sqlx::Error {
    sqlx::Error::Decode(message.into())
}

const COLUMNS: &str =
    "id, user_id, name, description, icon, color, schedule_days, created_at, updated_at";

/// Membuat habit baru milik `user_id`.
pub async fn create(pool: &SqlitePool, user_id: i64, input: &HabitInput) -> sqlx::Result<Habit> {
    let now = Utc::now();
    let sql = format!(
        "INSERT INTO habits
            (user_id, name, description, icon, color, schedule_days, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)
         RETURNING {COLUMNS}"
    );
    let row = sqlx::query_as::<_, HabitRow>(&sql)
        .bind(user_id)
        .bind(&input.name)
        .bind(&input.description)
        .bind(&input.icon)
        .bind(input.color.as_str())
        .bind(i64::from(input.schedule.bits()))
        .bind(now)
        .bind(now)
        .fetch_one(pool)
        .await?;
    Habit::try_from(row)
}

/// Semua habit milik `user_id`, urut dari yang paling lama dibuat.
pub async fn list_for_user(pool: &SqlitePool, user_id: i64) -> sqlx::Result<Vec<Habit>> {
    let sql = format!("SELECT {COLUMNS} FROM habits WHERE user_id = ? ORDER BY created_at, id");
    let rows = sqlx::query_as::<_, HabitRow>(&sql)
        .bind(user_id)
        .fetch_all(pool)
        .await?;
    rows.into_iter().map(Habit::try_from).collect()
}

/// Satu habit, hanya jika milik `user_id`.
pub async fn find_for_user(
    pool: &SqlitePool,
    user_id: i64,
    habit_id: i64,
) -> sqlx::Result<Option<Habit>> {
    let sql = format!("SELECT {COLUMNS} FROM habits WHERE id = ? AND user_id = ?");
    let row = sqlx::query_as::<_, HabitRow>(&sql)
        .bind(habit_id)
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
    row.map(Habit::try_from).transpose()
}

/// Mengubah habit. Mengembalikan `None` jika habit tidak ada atau bukan milik `user_id`.
pub async fn update(
    pool: &SqlitePool,
    user_id: i64,
    habit_id: i64,
    input: &HabitInput,
) -> sqlx::Result<Option<Habit>> {
    let sql = format!(
        "UPDATE habits
         SET name = ?, description = ?, icon = ?, color = ?, schedule_days = ?, updated_at = ?
         WHERE id = ? AND user_id = ?
         RETURNING {COLUMNS}"
    );
    let row = sqlx::query_as::<_, HabitRow>(&sql)
        .bind(&input.name)
        .bind(&input.description)
        .bind(&input.icon)
        .bind(input.color.as_str())
        .bind(i64::from(input.schedule.bits()))
        .bind(Utc::now())
        .bind(habit_id)
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
    row.map(Habit::try_from).transpose()
}

/// Menghapus habit beserta semua check-in-nya (ON DELETE CASCADE).
/// Mengembalikan `true` jika ada yang terhapus.
pub async fn delete(pool: &SqlitePool, user_id: i64, habit_id: i64) -> sqlx::Result<bool> {
    let result = sqlx::query("DELETE FROM habits WHERE id = ? AND user_id = ?")
        .bind(habit_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}
