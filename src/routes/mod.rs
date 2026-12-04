//! Daftar route aplikasi, setara `routes/web.php` di Laravel.

mod auth;
mod checkins;
mod dashboard;
mod export;
pub(crate) mod habit_form;
mod habits;
mod layout;
mod theme;
mod tokens;
pub(crate) mod view;

use anyhow::Context;
use askama::Template;
use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::response::Html;
use axum::routing::{get, post};
use serde::Serialize;
use tower_http::trace::TraceLayer;
use tower_sessions::cookie::SameSite;
use tower_sessions::cookie::time::Duration;
use tower_sessions::{Expiry, SessionManagerLayer};
use tower_sessions_sqlx_store::SqliteStore;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// Menyusun semua route menjadi satu `Router`.
pub fn router(state: AppState) -> Router {
    // Session disimpan di tabel `tower_sessions`; browser hanya memegang id-nya.
    let session_layer = SessionManagerLayer::new(SqliteStore::new(state.db.clone()))
        .with_name("rutin_session")
        .with_http_only(true) // tidak bisa dibaca JavaScript
        .with_same_site(SameSite::Lax) // tidak ikut terkirim dari form situs lain
        .with_secure(state.secure_cookies)
        .with_expiry(Expiry::OnInactivity(Duration::days(30)));

    Router::new()
        .route("/", get(dashboard::show))
        .route("/register", get(auth::register_page).post(auth::register))
        .route("/login", get(auth::login_page).post(auth::login))
        .route("/logout", post(auth::logout))
        .route("/habits", get(habits::index).post(habits::create))
        .route("/habits/new", get(habits::new))
        .route("/habits/{id}", get(habits::show).post(habits::update))
        .route("/habits/{id}/edit", get(habits::edit))
        .route("/habits/{id}/delete", post(habits::delete))
        .route("/habits/{id}/checkin", post(checkins::check_in))
        .route("/habits/{id}/checkin/undo", post(checkins::undo))
        .route("/export.csv", get(export::checkins_csv))
        .route("/theme", post(theme::set))
        .route("/settings/tokens", get(tokens::index).post(tokens::create))
        .route("/settings/tokens/{id}/delete", post(tokens::delete))
        .route("/health", get(health))
        .nest("/api", crate::api::router())
        .fallback(not_found)
        .layer(session_layer)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// Merender template Askama menjadi HTML.
pub(crate) fn render(template: &impl Template) -> AppResult<Html<String>> {
    let html = template.render().context("gagal merender template")?;
    Ok(Html(html))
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
