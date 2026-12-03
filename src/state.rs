//! State bersama yang bisa diakses semua handler.
//!
//! Mirip service container Laravel: tempat menaruh "layanan" yang dipakai
//! banyak controller. Axum meng-`clone` state untuk setiap request, jadi
//! isinya harus murah di-clone. `SqlitePool` di dalamnya memakai `Arc`
//! (penghitung referensi), sehingga clone hanya menambah angka penghitung,
//! bukan membuka koneksi baru.

use sqlx::SqlitePool;

#[derive(Debug, Clone)]
pub struct AppState {
    pub db: SqlitePool,
    /// Kirim cookie session hanya lewat HTTPS. Wajib `true` di produksi.
    pub secure_cookies: bool,
}

impl AppState {
    pub fn new(db: SqlitePool, secure_cookies: bool) -> Self {
        Self { db, secure_cookies }
    }
}
