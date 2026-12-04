//! Akses database SQLite.
//!
//! Setiap submodul berisi query untuk satu tabel, mirip Model Eloquent
//! tetapi ditulis dengan SQL biasa. Query selalu memakai parameter `?`
//! (bukan string yang disambung), jadi aman dari SQL injection.

pub mod api_tokens;
pub mod checkins;
pub mod habits;
pub mod users;

use std::str::FromStr;
use std::time::Duration;

use anyhow::Context;
use sqlx::SqlitePool;
use sqlx::migrate::Migrator;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use tower_sessions_sqlx_store::SqliteStore;

/// Semua file di folder `migrations/`, ditanam ke dalam binary saat compile.
pub static MIGRATOR: Migrator = sqlx::migrate!();

/// Membuka pool koneksi lalu menjalankan migration yang belum dijalankan.
///
/// Setara `php artisan migrate` yang otomatis dijalankan setiap aplikasi start.
/// Migration yang sudah pernah dijalankan dicatat di tabel `_sqlx_migrations`
/// sehingga tidak dijalankan dua kali.
pub async fn connect(database_url: &str) -> anyhow::Result<SqlitePool> {
    let in_memory = database_url.contains(":memory:");

    let mut options = SqliteConnectOptions::from_str(database_url)
        .with_context(|| format!("DATABASE_URL tidak valid: {database_url}"))?
        .create_if_missing(true)
        .foreign_keys(true) // wajib agar ON DELETE CASCADE berjalan
        .busy_timeout(Duration::from_secs(5));

    if !in_memory {
        // WAL: pembaca tidak memblokir penulis, cocok untuk web server.
        options = options.journal_mode(SqliteJournalMode::Wal);
    }

    let pool_options = if in_memory {
        // Database in-memory hilang saat koneksinya ditutup, dan setiap
        // koneksi punya database sendiri. Jadi untuk test: satu koneksi
        // yang tidak pernah ditutup.
        SqlitePoolOptions::new()
            .max_connections(1)
            .idle_timeout(None)
            .max_lifetime(None)
    } else {
        SqlitePoolOptions::new().max_connections(5)
    };

    let pool = pool_options
        .connect_with(options)
        .await
        .context("gagal membuka database")?;

    MIGRATOR
        .run(&pool)
        .await
        .context("gagal menjalankan migration")?;

    // Tabel `tower_sessions` dibuat oleh library session-nya sendiri.
    SqliteStore::new(pool.clone())
        .migrate()
        .await
        .context("gagal membuat tabel session")?;

    Ok(pool)
}

/// Apakah error ini karena melanggar constraint UNIQUE?
pub(crate) fn is_unique_violation(err: &sqlx::Error) -> bool {
    matches!(err, sqlx::Error::Database(db_err) if db_err.is_unique_violation())
}
