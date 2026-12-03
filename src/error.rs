//! Tipe error aplikasi dan cara mengubahnya menjadi HTTP response.
//!
//! Perannya mirip `app/Exceptions/Handler.php` di Laravel: semua error dari
//! handler berakhir di satu tempat dan diubah menjadi response yang rapi.
//! Bedanya, di Rust error adalah *nilai* biasa (`Result::Err`), bukan exception
//! yang dilempar, jadi compiler memaksa kita menanganinya.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};

/// Semua error yang bisa dikembalikan handler.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// Data atau halaman tidak ditemukan (HTTP 404).
    #[error("tidak ditemukan")]
    NotFound,

    /// Belum login. Pengguna diarahkan ke halaman login.
    #[error("belum login")]
    Unauthorized,

    /// Error dari database. Diperlakukan sebagai error internal (HTTP 500).
    #[error(transparent)]
    Database(#[from] sqlx::Error),

    /// Error saat membaca atau menulis session (HTTP 500).
    #[error(transparent)]
    Session(#[from] tower_sessions::session::Error),

    /// Error tak terduga lainnya. Detailnya hanya ditulis ke log,
    /// pengguna cukup melihat pesan umum (HTTP 500).
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

/// Singkatan supaya handler cukup menulis `AppResult<Html<String>>`.
pub type AppResult<T> = Result<T, AppError>;

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = match &self {
            AppError::NotFound => (StatusCode::NOT_FOUND, "Halaman tidak ditemukan"),
            AppError::Unauthorized => return Redirect::to("/login").into_response(),
            AppError::Database(err) => {
                tracing::error!(error = ?err, "kesalahan database");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Terjadi kesalahan di server",
                )
            }
            AppError::Session(err) => {
                tracing::error!(error = ?err, "kesalahan session");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Terjadi kesalahan di server",
                )
            }
            AppError::Internal(err) => {
                tracing::error!(error = ?err, "kesalahan internal");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Terjadi kesalahan di server",
                )
            }
        };
        (status, message).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unauthorized_redirects_to_login() {
        let response = AppError::Unauthorized.into_response();
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()["location"], "/login");
    }

    #[test]
    fn not_found_maps_to_404() {
        let response = AppError::NotFound.into_response();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn internal_maps_to_500() {
        let response = AppError::from(anyhow::anyhow!("database mati")).into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}
