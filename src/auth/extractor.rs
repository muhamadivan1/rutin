//! Extractor `AuthUser`: setara middleware `auth` di Laravel.
//!
//! Cukup tambahkan parameter `AuthUser(user): AuthUser` di handler. Axum
//! menjalankan kode di bawah sebelum handler dipanggil:
//! - jika pengguna login, handler menerima data `User`-nya;
//! - jika belum, handler **tidak dijalankan** dan pengguna diarahkan ke /login.

use axum::extract::FromRequestParts;
use axum::http::HeaderMap;
use axum::http::request::Parts;
use tower_sessions::Session;

use crate::db::users::{self, User};
use crate::error::AppError;
use crate::state::AppState;

/// Pengguna yang sedang login.
#[derive(Debug, Clone)]
pub struct AuthUser(pub User);

/// Apakah request ini dikirim oleh HTMX? HTMX selalu menambahkan
/// header `HX-Request: true` pada request yang ia buat.
pub fn is_htmx(headers: &HeaderMap) -> bool {
    headers
        .get("hx-request")
        .is_some_and(|value| value == "true")
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let htmx = is_htmx(&parts.headers);
        let session = Session::from_request_parts(parts, state)
            .await
            .map_err(|(_, message)| AppError::Internal(anyhow::anyhow!(message)))?;

        let Some(user_id) = super::current_user_id(&session).await? else {
            return Err(AppError::Unauthorized { htmx });
        };

        match users::find_by_id(&state.db, user_id).await? {
            Some(user) => Ok(AuthUser(user)),
            None => {
                // Session menunjuk ke pengguna yang sudah tidak ada.
                super::log_out(&session).await?;
                Err(AppError::Unauthorized { htmx })
            }
        }
    }
}
