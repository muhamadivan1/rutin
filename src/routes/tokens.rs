//! Halaman pengelolaan token REST API.
//!
//! | Method | URL                              | Fungsi                         |
//! |--------|----------------------------------|--------------------------------|
//! | GET    | /settings/tokens                 | daftar token + form buat token |
//! | POST   | /settings/tokens                 | buat token baru                |
//! | POST   | /settings/tokens/{id}/delete     | cabut token                    |
//!
//! Token asli hanya ditampilkan **sekali**, di halaman balasan POST. Setelah
//! itu yang tersisa di database hanya hash-nya, jadi token yang hilang tidak
//! bisa dilihat lagi: buat saja yang baru. Mirip Personal Access Token di
//! Laravel Sanctum.

use askama::Template;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum_extra::extract::Form;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use tower_sessions::Session;

use super::layout::{Layout, flash};
use crate::auth::AuthUser;
use crate::db::api_tokens::{self, ApiToken, MAX_PER_USER};
use crate::domain::time::APP_TIMEZONE;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

pub const MAX_NAME_CHARS: usize = 50;

/// Satu token, siap tampil.
pub struct TokenRow {
    pub id: i64,
    pub name: String,
    pub prefix: String,
    pub created: String,
    pub last_used: String,
}

impl From<ApiToken> for TokenRow {
    fn from(token: ApiToken) -> Self {
        Self {
            id: token.id,
            name: token.name,
            prefix: token.prefix,
            created: format_time(token.created_at),
            last_used: token
                .last_used_at
                .map(format_time)
                .unwrap_or_else(|| "Belum pernah".to_string()),
        }
    }
}

/// Waktu dalam WIB, misalnya "04-12-2026 09:15".
fn format_time(at: DateTime<Utc>) -> String {
    at.with_timezone(&APP_TIMEZONE)
        .format("%d-%m-%Y %H:%M")
        .to_string()
}

#[derive(Template)]
#[template(path = "settings/tokens.html")]
struct TokensPage {
    layout: Layout,
    tokens: Vec<TokenRow>,
    /// Token yang baru dibuat; hanya terisi tepat setelah POST berhasil.
    new_token: Option<String>,
    name: String,
    error: Option<String>,
    max: i64,
}

impl TokensPage {
    fn limit_reached(&self) -> bool {
        self.tokens.len() as i64 >= self.max
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct TokenForm {
    #[serde(default)]
    pub name: String,
}

/// Memeriksa nama token. Mengembalikan nama yang sudah di-trim.
pub fn validate_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        Err("Nama token wajib diisi.".to_string())
    } else if name.chars().count() > MAX_NAME_CHARS {
        Err(format!("Nama maksimal {MAX_NAME_CHARS} karakter."))
    } else {
        Ok(name)
    }
}

async fn page(
    state: &AppState,
    session: &Session,
    user: &crate::db::users::User,
) -> AppResult<TokensPage> {
    let tokens = api_tokens::list_for_user(&state.db, user.id).await?;
    Ok(TokensPage {
        layout: Layout::new(user, session).await?,
        tokens: tokens.into_iter().map(TokenRow::from).collect(),
        new_token: None,
        name: String::new(),
        error: None,
        max: MAX_PER_USER,
    })
}

/// GET /settings/tokens
pub async fn index(
    State(state): State<AppState>,
    session: Session,
    AuthUser(user): AuthUser,
) -> AppResult<Html<String>> {
    super::render(&page(&state, &session, &user).await?)
}

/// POST /settings/tokens
pub async fn create(
    State(state): State<AppState>,
    session: Session,
    AuthUser(user): AuthUser,
    Form(form): Form<TokenForm>,
) -> AppResult<Response> {
    let checked = match validate_name(&form.name) {
        Err(message) => Err(message),
        Ok(_) if api_tokens::count_for_user(&state.db, user.id).await? >= MAX_PER_USER => Err(
            format!("Maksimal {MAX_PER_USER} token. Cabut token lama terlebih dahulu."),
        ),
        Ok(name) => Ok(name),
    };

    let name = match checked {
        Ok(name) => name,
        Err(error) => {
            let mut page = page(&state, &session, &user).await?;
            page.error = Some(error);
            page.name = form.name;
            return Ok((StatusCode::UNPROCESSABLE_ENTITY, super::render(&page)?).into_response());
        }
    };

    let (_, secret) = api_tokens::create(&state.db, user.id, name).await?;

    let mut page = page(&state, &session, &user).await?;
    page.new_token = Some(secret);
    Ok((
        // Halaman berisi rahasia: jangan disimpan di cache browser.
        [(header::CACHE_CONTROL, "no-store")],
        super::render(&page)?,
    )
        .into_response())
}

/// POST /settings/tokens/{id}/delete
pub async fn delete(
    State(state): State<AppState>,
    session: Session,
    AuthUser(user): AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Redirect> {
    if !api_tokens::delete(&state.db, user.id, id).await? {
        return Err(AppError::NotFound);
    }
    flash(&session, "Token berhasil dicabut.").await?;
    Ok(Redirect::to("/settings/tokens"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_is_trimmed_and_limited() {
        assert_eq!(validate_name("  Skrip harian "), Ok("Skrip harian"));
        assert!(validate_name("   ").is_err());
        assert!(validate_name(&"a".repeat(50)).is_ok());
        assert!(validate_name(&"a".repeat(51)).is_err());
    }

    #[test]
    fn time_is_shown_in_jakarta() {
        let at = DateTime::parse_from_rfc3339("2026-12-03T17:30:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(format_time(at), "04-12-2026 00:30");
    }
}
