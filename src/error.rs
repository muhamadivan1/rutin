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
    ///
    /// `htmx: true` jika request dikirim HTMX (bukan navigasi biasa).
    /// Redirect biasa tidak bisa dipakai di situ: HTMX akan mengikuti
    /// redirect diam-diam lalu menempelkan halaman login *di dalam* baris
    /// habit. Karena itu dipakai header `HX-Redirect` yang menyuruh
    /// browser pindah halaman sepenuhnya.
    #[error("belum login")]
    Unauthorized { htmx: bool },

    /// Permintaan valid secara format, tapi tidak bisa diproses (HTTP 422).
    #[error("{0}")]
    Unprocessable(String),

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

const SERVER_ERROR: &str = "Terjadi kesalahan di server";

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            AppError::NotFound => {
                (StatusCode::NOT_FOUND, "Halaman tidak ditemukan").into_response()
            }
            AppError::Unauthorized { htmx: false } => Redirect::to("/login").into_response(),
            AppError::Unauthorized { htmx: true } => {
                (StatusCode::UNAUTHORIZED, [("HX-Redirect", "/login")]).into_response()
            }
            AppError::Unprocessable(message) => {
                (StatusCode::UNPROCESSABLE_ENTITY, message).into_response()
            }
            AppError::Database(err) => {
                tracing::error!(error = ?err, "kesalahan database");
                (StatusCode::INTERNAL_SERVER_ERROR, SERVER_ERROR).into_response()
            }
            AppError::Session(err) => {
                tracing::error!(error = ?err, "kesalahan session");
                (StatusCode::INTERNAL_SERVER_ERROR, SERVER_ERROR).into_response()
            }
            AppError::Internal(err) => {
                tracing::error!(error = ?err, "kesalahan internal");
                (StatusCode::INTERNAL_SERVER_ERROR, SERVER_ERROR).into_response()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unauthorized_redirects_to_login() {
        let response = AppError::Unauthorized { htmx: false }.into_response();
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()["location"], "/login");
    }

    #[test]
    fn unauthorized_htmx_uses_hx_redirect_header() {
        let response = AppError::Unauthorized { htmx: true }.into_response();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(response.headers()["hx-redirect"], "/login");
    }

    #[test]
    fn unprocessable_maps_to_422() {
        let response = AppError::Unprocessable("tidak bisa".into()).into_response();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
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
