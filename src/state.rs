//! State bersama yang bisa diakses semua handler.
//!
//! Mirip service container Laravel: tempat menaruh "layanan" yang dipakai
//! banyak controller. Mulai Tahap 2 di sini akan ada pool koneksi database.
//! Axum meng-`clone` state untuk setiap request, jadi isinya harus murah
//! di-clone (misalnya pool database yang di dalamnya memakai `Arc`).

#[derive(Debug, Clone, Default)]
pub struct AppState {}
