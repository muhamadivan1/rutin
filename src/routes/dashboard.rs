//! Halaman utama setelah login.

use askama::Template;
use axum::response::Html;

use crate::auth::AuthUser;
use crate::error::AppResult;

#[derive(Template)]
#[template(path = "dashboard.html")]
struct DashboardPage {
    user_name: String,
}

/// GET /: hanya untuk pengguna yang sudah login (lihat `AuthUser`).
pub async fn show(AuthUser(user): AuthUser) -> AppResult<Html<String>> {
    super::render(&DashboardPage {
        user_name: user.display_name,
    })
}
