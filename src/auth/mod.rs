//! Autentikasi: hash password, session, dan extractor pengguna login.

pub mod api_token;
pub mod extractor;
pub mod password;

use tower_sessions::Session;

pub use extractor::{AuthUser, is_htmx};

/// Kunci di session tempat id pengguna yang login disimpan.
pub const USER_ID_KEY: &str = "user_id";

/// Id pengguna yang sedang login, jika ada.
pub async fn current_user_id(
    session: &Session,
) -> Result<Option<i64>, tower_sessions::session::Error> {
    session.get::<i64>(USER_ID_KEY).await
}

/// Menandai pengguna sebagai login.
///
/// `cycle_id` mengganti id session lama dengan yang baru untuk mencegah
/// *session fixation* (setara `$request->session()->regenerate()` di Laravel).
pub async fn log_in(session: &Session, user_id: i64) -> Result<(), tower_sessions::session::Error> {
    session.cycle_id().await?;
    session.insert(USER_ID_KEY, user_id).await
}

/// Menghapus seluruh isi session dan cookie-nya.
pub async fn log_out(session: &Session) -> Result<(), tower_sessions::session::Error> {
    session.flush().await
}
