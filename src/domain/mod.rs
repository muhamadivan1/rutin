//! Logika bisnis murni: tanpa database, tanpa HTTP, tanpa async.
//!
//! Semua fungsi di sini hanya menerima data dan mengembalikan hasil, sehingga
//! mudah dan cepat dites. Mirip Service/Action class di Laravel yang tidak
//! menyentuh `DB::` atau `request()` sama sekali.

pub mod habit;
pub mod heatmap;
pub mod schedule;
pub mod stats;
pub mod streak;
pub mod time;
