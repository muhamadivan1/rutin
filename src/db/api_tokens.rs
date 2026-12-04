//! Query tabel `api_tokens`.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, SqlitePool};

use super::users::User;
use crate::auth::api_token;

/// Maksimal token aktif per pengguna.
pub const MAX_PER_USER: i64 = 10;

/// Token yang tersimpan. Token aslinya tidak pernah ada di sini.
#[derive(Debug, Clone, FromRow)]
pub struct ApiToken {
    pub id: i64,
    pub name: String,
    pub prefix: String,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

/// Membuat token baru. Mengembalikan data token beserta token asli yang
/// harus ditunjukkan ke pengguna **sekali ini saja**.
pub async fn create(
    pool: &SqlitePool,
    user_id: i64,
    name: &str,
) -> sqlx::Result<(ApiToken, String)> {
    let secret = api_token::generate();
    let token = sqlx::query_as::<_, ApiToken>(
        "INSERT INTO api_tokens (user_id, name, token_hash, prefix, created_at)
         VALUES (?, ?, ?, ?, ?)
         RETURNING id, name, prefix, created_at, last_used_at",
    )
    .bind(user_id)
    .bind(name)
    .bind(api_token::hash(&secret))
    .bind(api_token::display_prefix(&secret))
    .bind(Utc::now())
    .fetch_one(pool)
    .await?;
    Ok((token, secret))
}

/// Token milik pengguna, yang terbaru di atas.
pub async fn list_for_user(pool: &SqlitePool, user_id: i64) -> sqlx::Result<Vec<ApiToken>> {
    sqlx::query_as(
        "SELECT id, name, prefix, created_at, last_used_at
         FROM api_tokens WHERE user_id = ? ORDER BY created_at DESC, id DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
}

pub async fn count_for_user(pool: &SqlitePool, user_id: i64) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT COUNT(*) FROM api_tokens WHERE user_id = ?")
        .bind(user_id)
        .fetch_one(pool)
        .await
}

/// Mencabut token. `false` jika token tidak ada atau bukan milik `user_id`.
pub async fn delete(pool: &SqlitePool, user_id: i64, token_id: i64) -> sqlx::Result<bool> {
    let result = sqlx::query("DELETE FROM api_tokens WHERE id = ? AND user_id = ?")
        .bind(token_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// Mencari pemilik token, sekaligus mencatat waktu pemakaian terakhir.
pub async fn authenticate(pool: &SqlitePool, secret: &str) -> sqlx::Result<Option<User>> {
    if !api_token::looks_valid(secret) {
        return Ok(None);
    }
    let hash = api_token::hash(secret);

    let user = sqlx::query_as::<_, User>(
        "SELECT u.id, u.email, u.display_name, u.password_hash, u.created_at
         FROM api_tokens t JOIN users u ON u.id = t.user_id
         WHERE t.token_hash = ?",
    )
    .bind(&hash)
    .fetch_optional(pool)
    .await?;

    if user.is_some() {
        sqlx::query("UPDATE api_tokens SET last_used_at = ? WHERE token_hash = ?")
            .bind(Utc::now())
            .bind(&hash)
            .execute(pool)
            .await?;
    }
    Ok(user)
}
