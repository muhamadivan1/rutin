//! Extractor khusus API.
//!
//! - `ApiUser`: pemilik token dari header `Authorization: Bearer ...`.
//!   Setara guard `auth:sanctum` di Laravel.
//! - `ApiJson` dan `ApiPath`: sama dengan `Json` dan `Path` bawaan Axum,
//!   tetapi jika gagal membalas error JSON kita (`ApiError`), bukan teks biasa.

use axum::extract::{FromRequest, FromRequestParts};
use axum::http::header;
use axum::http::request::Parts;

use super::error::ApiError;
use crate::db::api_tokens;
use crate::db::users::User;
use crate::state::AppState;

/// Pengguna pemilik token API.
#[derive(Debug, Clone)]
pub struct ApiUser(pub User);

/// Mengambil token dari nilai header `Authorization`.
/// Nama skema tidak peka huruf besar/kecil (`Bearer` = `bearer`).
pub fn bearer_token(value: &str) -> Option<&str> {
    let (scheme, token) = value.trim().split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then(|| token.trim())
        .filter(|token| !token.is_empty())
}

impl FromRequestParts<AppState> for ApiUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(bearer_token)
            .ok_or(ApiError::Unauthorized)?;

        api_tokens::authenticate(&state.db, token)
            .await?
            .map(ApiUser)
            .ok_or(ApiError::Unauthorized)
    }
}

/// `Json<T>` dengan error berformat API.
#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(ApiError))]
pub struct ApiJson<T>(pub T);

/// `Path<T>` dengan error berformat API.
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Path), rejection(ApiError))]
pub struct ApiPath<T>(pub T);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bearer_header() {
        assert_eq!(bearer_token("Bearer abc"), Some("abc"));
        assert_eq!(bearer_token("bearer   abc "), Some("abc"));
        assert_eq!(bearer_token("Basic abc"), None);
        assert_eq!(bearer_token("Bearer "), None);
        assert_eq!(bearer_token("abc"), None);
    }
}
