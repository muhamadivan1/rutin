//! Helper bersama untuk integration test.
//! Setiap test mendapat database SQLite in-memory baru yang kosong,
//! mirip trait `RefreshDatabase` di Laravel.

#![allow(dead_code)] // tidak semua file test memakai semua helper

use axum::Router;
use rutin::build_app;
use rutin::db::users::{self, User};
use rutin::state::AppState;
use sqlx::SqlitePool;

pub async fn test_pool() -> SqlitePool {
    rutin::db::connect("sqlite::memory:").await.unwrap()
}

pub async fn test_app() -> Router {
    build_app(AppState::new(test_pool().await))
}

pub async fn create_user(pool: &SqlitePool, email: &str) -> User {
    users::create(pool, email, "Pengguna Test", "hash-palsu")
        .await
        .unwrap()
}
