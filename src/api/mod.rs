//! REST API berbasis token, untuk aplikasi atau skrip di luar browser.
//!
//! | URL                  | Isi                                         |
//! |----------------------|---------------------------------------------|
//! | /api/v1/...          | endpoint (lihat `handlers.rs`)              |
//! | /api/openapi.json    | dokumen OpenAPI 3.1, dibuat dari kode       |
//! | /api/docs            | Swagger UI untuk mencoba endpoint di browser |
//!
//! Autentikasi memakai header `Authorization: Bearer rutin_...`, bukan cookie.
//! Karena browser tidak pernah mengirim header ini otomatis, API tidak
//! membutuhkan perlindungan CSRF.

pub mod error;
pub mod extract;
pub mod handlers;
pub mod schema;

use axum::Json;
use axum::Router;
use axum::http::header;
use axum::response::{Html, IntoResponse};
use axum::routing::{get, put};
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};

use crate::state::AppState;
use error::ApiError;

/// Dokumen OpenAPI. Daftar `paths` dan `schemas` dicek compiler: jika
/// handler atau struct dihapus, kode ini gagal di-compile.
#[derive(OpenApi)]
#[openapi(
    info(
        title = "Rutin API",
        description = "REST API habit tracker Rutin. Buat token di halaman **Token API** \
                       (`/settings/tokens`), lalu klik tombol **Authorize** dan tempel token-nya.",
    ),
    paths(
        handlers::me,
        handlers::stats,
        handlers::list_habits,
        handlers::create_habit,
        handlers::get_habit,
        handlers::update_habit,
        handlers::delete_habit,
        handlers::list_checkins,
        handlers::check_in_today,
        handlers::undo_today,
    ),
    components(schemas(error::ErrorBody, error::ErrorDetail)),
    modifiers(&BearerAuth),
    security(("bearer" = [])),
    tags(
        (name = "akun", description = "Pemilik token dan ringkasan"),
        (name = "habit", description = "CRUD habit"),
        (name = "check-in", description = "Check-in harian"),
    )
)]
pub struct ApiDoc;

/// Menambahkan skema keamanan "bearer" ke dokumen.
struct BearerAuth;

impl Modify for BearerAuth {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "bearer",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .bearer_format("rutin_...")
                    .build(),
            ),
        );
    }
}

/// Route API; dipasang di bawah `/api`.
pub fn router() -> Router<AppState> {
    let v1 = Router::new()
        .route("/me", get(handlers::me))
        .route("/stats", get(handlers::stats))
        .route(
            "/habits",
            get(handlers::list_habits).post(handlers::create_habit),
        )
        .route(
            "/habits/{id}",
            get(handlers::get_habit)
                .put(handlers::update_habit)
                .delete(handlers::delete_habit),
        )
        .route("/habits/{id}/checkins", get(handlers::list_checkins))
        .route(
            "/habits/{id}/checkins/today",
            put(handlers::check_in_today).delete(handlers::undo_today),
        );

    Router::new()
        .nest("/v1", v1)
        .route("/openapi.json", get(openapi_json))
        .route("/docs", get(docs))
        // URL /api/... yang tidak dikenal tetap dibalas JSON, bukan HTML.
        .fallback(not_found)
}

async fn not_found() -> ApiError {
    ApiError::NotFound
}

/// GET /api/openapi.json
async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

/// GET /api/docs: Swagger UI dari CDN, membaca /api/openapi.json.
async fn docs() -> impl IntoResponse {
    (
        [(header::CACHE_CONTROL, "no-cache")],
        Html(include_str!("docs.html")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_lists_every_endpoint() {
        let doc = ApiDoc::openapi();
        let paths: Vec<&str> = doc.paths.paths.keys().map(String::as_str).collect();
        assert_eq!(
            paths,
            [
                "/api/v1/habits",
                "/api/v1/habits/{id}",
                "/api/v1/habits/{id}/checkins",
                "/api/v1/habits/{id}/checkins/today",
                "/api/v1/me",
                "/api/v1/stats",
            ]
        );
        assert!(
            doc.components
                .is_some_and(|c| c.security_schemes.contains_key("bearer"))
        );
    }
}
