//! Registrasi, login, dan logout.
//! Setara `RegisteredUserController` dan `AuthenticatedSessionController`
//! di Laravel Breeze.

use askama::Template;
use axum::Form;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use tower_sessions::Session;

use crate::auth::{self, password};
use crate::db::users::{self, CreateUserError};
use crate::error::AppResult;
use crate::state::AppState;

const MIN_PASSWORD_CHARS: usize = 8;
const MAX_PASSWORD_CHARS: usize = 128;
const MAX_NAME_CHARS: usize = 50;
const MAX_EMAIL_CHARS: usize = 254;

// ======================= Registrasi =======================

/// Isi form registrasi. Nama field harus sama dengan atribut `name` di HTML.
#[derive(Debug, Deserialize)]
pub struct RegisterForm {
    pub email: String,
    pub display_name: String,
    pub password: String,
    pub password_confirmation: String,
}

/// Pesan error per field. `None` artinya field itu valid.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RegisterErrors {
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub password: Option<String>,
    pub password_confirmation: Option<String>,
}

impl RegisterErrors {
    fn is_empty(&self) -> bool {
        self.email.is_none()
            && self.display_name.is_none()
            && self.password.is_none()
            && self.password_confirmation.is_none()
    }
}

impl RegisterForm {
    /// Validasi seperti `$request->validate([...])` di Laravel.
    pub fn validate(&self) -> RegisterErrors {
        let mut errors = RegisterErrors::default();

        let name = self.display_name.trim();
        if name.is_empty() {
            errors.display_name = Some("Nama wajib diisi.".into());
        } else if name.chars().count() > MAX_NAME_CHARS {
            errors.display_name = Some(format!("Nama maksimal {MAX_NAME_CHARS} karakter."));
        }

        if !is_valid_email(&normalize_email(&self.email)) {
            errors.email = Some("Format email tidak valid.".into());
        }

        let password_chars = self.password.chars().count();
        if password_chars < MIN_PASSWORD_CHARS {
            errors.password = Some(format!("Password minimal {MIN_PASSWORD_CHARS} karakter."));
        } else if password_chars > MAX_PASSWORD_CHARS {
            errors.password = Some(format!("Password maksimal {MAX_PASSWORD_CHARS} karakter."));
        }

        if self.password != self.password_confirmation {
            errors.password_confirmation = Some("Konfirmasi password tidak sama.".into());
        }

        errors
    }
}

#[derive(Template)]
#[template(path = "auth/register.html")]
struct RegisterPage {
    email: String,
    display_name: String,
    errors: RegisterErrors,
}

/// GET /register
pub async fn register_page(session: Session) -> AppResult<Response> {
    if auth::current_user_id(&session).await?.is_some() {
        return Ok(Redirect::to("/").into_response());
    }
    let page = RegisterPage {
        email: String::new(),
        display_name: String::new(),
        errors: RegisterErrors::default(),
    };
    Ok(super::render(&page)?.into_response())
}

/// POST /register
pub async fn register(
    State(state): State<AppState>,
    session: Session,
    Form(form): Form<RegisterForm>,
) -> AppResult<Response> {
    let mut errors = form.validate();
    let email = normalize_email(&form.email);
    let display_name = form.display_name.trim().to_string();

    if errors.is_empty() {
        let password_hash = password::hash(form.password).await?;
        match users::create(&state.db, &email, &display_name, &password_hash).await {
            Ok(user) => {
                auth::log_in(&session, user.id).await?;
                tracing::info!(user_id = user.id, "pengguna baru terdaftar");
                return Ok(Redirect::to("/").into_response());
            }
            Err(CreateUserError::EmailTaken) => {
                errors.email = Some("Email sudah terdaftar. Silakan masuk.".into());
            }
            Err(CreateUserError::Database(err)) => return Err(err.into()),
        }
    }

    // Tampilkan ulang form beserta pesan error. Password tidak dikembalikan.
    let page = RegisterPage {
        email,
        display_name,
        errors,
    };
    Ok((StatusCode::UNPROCESSABLE_ENTITY, super::render(&page)?).into_response())
}

// ======================= Login =======================

#[derive(Debug, Deserialize)]
pub struct LoginForm {
    pub email: String,
    pub password: String,
}

#[derive(Template)]
#[template(path = "auth/login.html")]
struct LoginPage {
    email: String,
    error: Option<String>,
}

/// GET /login
pub async fn login_page(session: Session) -> AppResult<Response> {
    if auth::current_user_id(&session).await?.is_some() {
        return Ok(Redirect::to("/").into_response());
    }
    let page = LoginPage {
        email: String::new(),
        error: None,
    };
    Ok(super::render(&page)?.into_response())
}

/// POST /login
pub async fn login(
    State(state): State<AppState>,
    session: Session,
    Form(form): Form<LoginForm>,
) -> AppResult<Response> {
    let email = normalize_email(&form.email);

    // "let chain": kedua syarat harus terpenuhi dalam satu `if`.
    if let Some(user) = users::find_by_email(&state.db, &email).await?
        && password::verify(form.password, user.password_hash).await?
    {
        auth::log_in(&session, user.id).await?;
        return Ok(Redirect::to("/").into_response());
    }

    // Pesan sengaja sama untuk "email tidak ada" dan "password salah",
    // supaya orang lain tidak bisa menebak email siapa saja yang terdaftar.
    let page = LoginPage {
        email,
        error: Some("Email atau password salah.".into()),
    };
    Ok((StatusCode::UNAUTHORIZED, super::render(&page)?).into_response())
}

// ======================= Logout =======================

/// POST /logout. Memakai POST (bukan GET) agar tidak bisa dipicu
/// hanya dengan memuat gambar atau link dari situs lain.
pub async fn logout(session: Session) -> AppResult<Redirect> {
    auth::log_out(&session).await?;
    Ok(Redirect::to("/login"))
}

// ======================= Helper =======================

/// Huruf kecil dan tanpa spasi di awal/akhir: "  Ivan@Mail.COM " -> "ivan@mail.com".
fn normalize_email(raw: &str) -> String {
    raw.trim().to_lowercase()
}

/// Pemeriksaan format email sederhana: `bagian@domain.tld`.
/// Pemeriksaan sesungguhnya adalah mengirim email verifikasi (di luar MVP).
fn is_valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains('@')
        && !email.contains(char::is_whitespace)
        && email.len() <= MAX_EMAIL_CHARS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_form() -> RegisterForm {
        RegisterForm {
            email: "ivan@example.com".into(),
            display_name: "Ivan".into(),
            password: "rahasia123".into(),
            password_confirmation: "rahasia123".into(),
        }
    }

    #[test]
    fn valid_form_has_no_errors() {
        assert_eq!(valid_form().validate(), RegisterErrors::default());
    }

    #[test]
    fn blank_name_is_rejected() {
        let form = RegisterForm {
            display_name: "   ".into(),
            ..valid_form()
        };
        assert!(form.validate().display_name.is_some());
    }

    #[test]
    fn long_name_is_rejected() {
        let form = RegisterForm {
            display_name: "a".repeat(51),
            ..valid_form()
        };
        assert!(form.validate().display_name.is_some());
    }

    #[test]
    fn short_password_is_rejected() {
        let form = RegisterForm {
            password: "pendek".into(),
            password_confirmation: "pendek".into(),
            ..valid_form()
        };
        assert!(form.validate().password.is_some());
    }

    #[test]
    fn password_length_counts_characters_not_bytes() {
        // 8 emoji = 8 karakter (tapi 32 byte): harus lolos.
        let form = RegisterForm {
            password: "🔒".repeat(8),
            password_confirmation: "🔒".repeat(8),
            ..valid_form()
        };
        assert!(form.validate().password.is_none());
    }

    #[test]
    fn mismatched_confirmation_is_rejected() {
        let form = RegisterForm {
            password_confirmation: "rahasia124".into(),
            ..valid_form()
        };
        assert!(form.validate().password_confirmation.is_some());
    }

    #[test]
    fn email_is_normalized() {
        assert_eq!(normalize_email("  Ivan@Example.COM "), "ivan@example.com");
    }

    #[test]
    fn email_format_checks() {
        assert!(is_valid_email("ivan@example.com"));
        assert!(is_valid_email("ivan.fadilah+rutin@mail.co.id"));
        assert!(!is_valid_email("ivan"));
        assert!(!is_valid_email("@example.com"));
        assert!(!is_valid_email("ivan@localhost"));
        assert!(!is_valid_email("ivan@.com"));
        assert!(!is_valid_email("ivan@example."));
        assert!(!is_valid_email("ivan@@example.com"));
        assert!(!is_valid_email("ivan fadilah@example.com"));
    }
}
