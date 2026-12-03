//! Daftar route aplikasi, setara `routes/web.php` di Laravel.

use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::response::Html;
use axum::routing::get;
use serde::Serialize;
use tower_http::trace::TraceLayer;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// Menyusun semua route menjadi satu `Router`.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/health", get(health))
        .fallback(not_found)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// Halaman sementara. Akan diganti template Askama di Tahap 4.
async fn index() -> Html<&'static str> {
    Html("<h1>Rutin</h1><p>Habit tracker: sedang dibangun.</p>")
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    version: &'static str,
}

/// Endpoint untuk health check (dipakai Docker/platform deploy).
/// Ikut memeriksa database, jadi hasilnya 500 jika database bermasalah.
async fn health(State(state): State<AppState>) -> AppResult<Json<HealthResponse>> {
    sqlx::query("SELECT 1").execute(&state.db).await?;
    Ok(Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
    }))
}

/// Dipanggil jika tidak ada route yang cocok.
async fn not_found() -> AppError {
    AppError::NotFound
}
