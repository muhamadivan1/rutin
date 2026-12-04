//! Rutin: habit tracker dengan streak.
//!
//! Kode utama ditaruh di library (`lib.rs`), sedangkan `main.rs` hanya
//! menyalakan server. Dengan begitu integration test di folder `tests/`
//! bisa memakai `build_app()` tanpa membuka port sungguhan.

pub mod api;
pub mod auth;
pub mod config;
pub mod db;
pub mod domain;
pub mod error;
pub mod healthcheck;
pub mod routes;
pub mod state;

use axum::Router;

use crate::state::AppState;

/// Membangun aplikasi lengkap (semua route + middleware).
pub fn build_app(state: AppState) -> Router {
    routes::router(state)
}
