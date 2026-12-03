//! Query tabel `checkins`.
//!
//! Fungsi di sini menerima `habit_id` tanpa memeriksa pemiliknya.
//! Handler wajib memastikan habit milik pengguna yang login terlebih dahulu
//! (lewat `habits::find_for_user`).

use std::collections::BTreeSet;

use chrono::{NaiveDate, Utc};
use sqlx::SqlitePool;

/// Menandai habit selesai pada `date`.
/// Mengembalikan `false` jika sudah pernah check-in di tanggal itu.
pub async fn insert(pool: &SqlitePool, habit_id: i64, date: NaiveDate) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "INSERT INTO checkins (habit_id, checked_on, created_at)
         VALUES (?, ?, ?)
         ON CONFLICT (habit_id, checked_on) DO NOTHING",
    )
    .bind(habit_id)
    .bind(date)
    .bind(Utc::now())
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Membatalkan check-in pada `date`.
/// Mengembalikan `false` jika memang belum check-in.
pub async fn delete(pool: &SqlitePool, habit_id: i64, date: NaiveDate) -> sqlx::Result<bool> {
    let result = sqlx::query("DELETE FROM checkins WHERE habit_id = ? AND checked_on = ?")
        .bind(habit_id)
        .bind(date)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// Semua tanggal check-in sebuah habit, sudah terurut.
pub async fn dates_for_habit(
    pool: &SqlitePool,
    habit_id: i64,
) -> sqlx::Result<BTreeSet<NaiveDate>> {
    let dates: Vec<NaiveDate> =
        sqlx::query_scalar("SELECT checked_on FROM checkins WHERE habit_id = ?")
            .bind(habit_id)
            .fetch_all(pool)
            .await?;
    Ok(dates.into_iter().collect())
}

/// Total check-in seluruh habit milik `user_id`.
pub async fn count_for_user(pool: &SqlitePool, user_id: i64) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT COUNT(*)
         FROM checkins c
         JOIN habits h ON h.id = c.habit_id
         WHERE h.user_id = ?",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await
}
