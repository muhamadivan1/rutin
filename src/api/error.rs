//! Error REST API. Berbeda dengan `AppError` (yang membalas HTML atau
//! redirect ke /login), semua error API dibalas JSON dengan bentuk sama:
//!
//! ```json
//! { "error": { "code": "validation_failed", "message": "...", "fields": { "name": "..." } } }
//! ```
//!
//! Mirip `$this->renderable()` di Laravel yang membalas JSON untuk route `api/*`.

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::rejection::{JsonRejection, PathRejection};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use utoipa::ToSchema;

/// Semua error yang bisa dikembalikan endpoint API.
#[derive(Debug)]
pub enum ApiError {
    /// Token tidak dikirim, salah format, atau sudah dicabut (401).
    Unauthorized,
    /// Data tidak ada atau bukan milik pemilik token (404).
    NotFound,
    /// Isi request tidak lolos validasi; pesan per field (422).
    Validation(BTreeMap<String, String>),
    /// Request valid, tapi tidak bisa dijalankan (422).
    Unprocessable(String),
    /// Request rusak: JSON tidak valid, Content-Type salah, id bukan angka.
    BadRequest { status: StatusCode, message: String },
    /// Error tak terduga; detail hanya ditulis ke log (500).
    Internal(anyhow::Error),
}

pub type ApiResult<T> = Result<T, ApiError>;

/// Bentuk body setiap error.
#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorBody {
    pub error: ErrorDetail,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorDetail {
    /// Kode tetap untuk dibaca program, misalnya `not_found`.
    pub code: String,
    /// Pesan untuk dibaca manusia (bahasa Indonesia).
    pub message: String,
    /// Hanya ada pada `validation_failed`: pesan per field.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<BTreeMap<String, String>>,
}

impl ApiError {
    fn parts(
        self,
    ) -> (
        StatusCode,
        &'static str,
        String,
        Option<BTreeMap<String, String>>,
    ) {
        match self {
            ApiError::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "Token API tidak valid. Kirim header `Authorization: Bearer <token>`.".into(),
                None,
            ),
            ApiError::NotFound => (
                StatusCode::NOT_FOUND,
                "not_found",
                "Data tidak ditemukan.".into(),
                None,
            ),
            ApiError::Validation(fields) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "validation_failed",
                "Data tidak valid.".into(),
                Some(fields),
            ),
            ApiError::Unprocessable(message) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "unprocessable",
                message,
                None,
            ),
            ApiError::BadRequest { status, message } => (status, "bad_request", message, None),
            ApiError::Internal(err) => {
                tracing::error!(error = ?err, "kesalahan internal API");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "Terjadi kesalahan di server.".into(),
                    None,
                )
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let unauthorized = matches!(self, ApiError::Unauthorized);
        let (status, code, message, fields) = self.parts();
        let body = Json(ErrorBody {
            error: ErrorDetail {
                code: code.to_string(),
                message,
                fields,
            },
        });
        if unauthorized {
            // Standar HTTP: 401 wajib memberi tahu skema autentikasi yang diminta.
            (status, [(header::WWW_AUTHENTICATE, "Bearer")], body).into_response()
        } else {
            (status, body).into_response()
        }
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        ApiError::Internal(err.into())
    }
}

/// JSON rusak atau tidak cocok dengan skema.
impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        ApiError::BadRequest {
            status: rejection.status(),
            message: rejection.body_text(),
        }
    }
}

/// Parameter URL tidak valid, misalnya `/habits/abc`.
impl From<PathRejection> for ApiError {
    fn from(rejection: PathRejection) -> Self {
        ApiError::BadRequest {
            status: StatusCode::BAD_REQUEST,
            message: rejection.body_text(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unauthorized_has_www_authenticate_header() {
        let response = ApiError::Unauthorized.into_response();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(response.headers()[header::WWW_AUTHENTICATE], "Bearer");
    }

    #[test]
    fn validation_is_422() {
        let fields = BTreeMap::from([("name".to_string(), "wajib".to_string())]);
        let response = ApiError::Validation(fields).into_response();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[test]
    fn internal_hides_details() {
        let (status, code, message, _) = ApiError::Internal(anyhow::anyhow!("rahasia")).parts();
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(code, "internal_error");
        assert!(!message.contains("rahasia"));
    }
}
