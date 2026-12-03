//! Query tabel `users`.

use std::fmt;

use chrono::{DateTime, Utc};
use sqlx::{FromRow, SqlitePool};

/// Satu baris tabel `users`.
#[derive(Clone, FromRow)]
pub struct User {
    pub id: i64,
    pub email: String,
    pub display_name: String,
    pub password_hash: String,
    pub created_at: DateTime<Utc>,
}

/// `Debug` ditulis manual (bukan `#[derive(Debug)]`) supaya hash password
/// tidak pernah ikut tercetak ke log secara tidak sengaja.
impl fmt::Debug for User {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("User")
            .field("id", &self.id)
            .field("email", &self.email)
            .field("display_name", &self.display_name)
            .field("password_hash", &"[disembunyikan]")
            .field("created_at", &self.created_at)
            .finish()
    }
}

/// Error saat mendaftarkan pengguna baru.
#[derive(Debug, thiserror::Error)]
pub enum CreateUserError {
    #[error("email sudah terdaftar")]
    EmailTaken,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

/// Menyimpan pengguna baru. `password_hash` harus sudah di-hash (Tahap 3).
pub async fn create(
    pool: &SqlitePool,
    email: &str,
    display_name: &str,
    password_hash: &str,
) -> Result<User, CreateUserError> {
    let result = sqlx::query_as::<_, User>(
        "INSERT INTO users (email, display_name, password_hash, created_at)
         VALUES (?, ?, ?, ?)
         RETURNING id, email, display_name, password_hash, created_at",
    )
    .bind(email)
    .bind(display_name)
    .bind(password_hash)
    .bind(Utc::now())
    .fetch_one(pool)
    .await;

    match result {
        Ok(user) => Ok(user),
        Err(err) if super::is_unique_violation(&err) => Err(CreateUserError::EmailTaken),
        Err(err) => Err(CreateUserError::Database(err)),
    }
}

/// Mencari pengguna berdasarkan email (tidak peka huruf besar/kecil).
pub async fn find_by_email(pool: &SqlitePool, email: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as::<_, User>(
        "SELECT id, email, display_name, password_hash, created_at
         FROM users WHERE email = ?",
    )
    .bind(email)
    .fetch_optional(pool)
    .await
}

/// Mencari pengguna berdasarkan id.
pub async fn find_by_id(pool: &SqlitePool, id: i64) -> sqlx::Result<Option<User>> {
    sqlx::query_as::<_, User>(
        "SELECT id, email, display_name, password_hash, created_at
         FROM users WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}
