//! Data yang dibutuhkan `templates/layouts/app.html` di setiap halaman
//! setelah login, plus flash message.
//!
//! Flash message = pesan sekali tampil setelah redirect, misalnya
//! "Habit berhasil dibuat". Setara `session()->flash()` di Laravel.

use tower_sessions::Session;

use crate::db::users::User;
use crate::error::AppResult;

const FLASH_KEY: &str = "flash";

/// Data layout untuk halaman yang memerlukan login.
pub struct Layout {
    pub user_name: String,
    pub flash: Option<String>,
}

impl Layout {
    /// Menyiapkan layout dan mengambil (sekaligus menghapus) flash message.
    pub async fn new(user: &User, session: &Session) -> AppResult<Self> {
        let flash = session.remove::<String>(FLASH_KEY).await?;
        Ok(Self {
            user_name: user.display_name.clone(),
            flash,
        })
    }
}

/// Menyimpan pesan yang akan tampil di halaman berikutnya.
pub async fn flash(session: &Session, message: impl Into<String>) -> AppResult<()> {
    session.insert(FLASH_KEY, message.into()).await?;
    Ok(())
}
