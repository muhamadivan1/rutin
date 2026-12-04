//! Pilihan tema tampilan: terang, gelap, atau mengikuti sistem operasi.
//!
//! | Method | URL     | Fungsi                                    |
//! |--------|---------|-------------------------------------------|
//! | POST   | /theme  | simpan pilihan tema di cookie, lalu kembali |
//!
//! Pilihan disimpan di cookie `rutin_theme` (bukan di database) supaya
//! juga berlaku di halaman login. Script kecil di `templates/base.html`
//! membaca cookie ini sebelum halaman digambar, jadi tidak ada kedipan putih.
//!
//! Dengan JavaScript, tombol tema langsung mengganti cookie di browser tanpa
//! request. Route ini adalah cadangan saat JavaScript mati.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::IntoResponse;
use axum_extra::extract::Form;
use serde::Deserialize;

use crate::state::AppState;

pub const COOKIE_NAME: &str = "rutin_theme";

/// Satu tahun, dalam detik.
const MAX_AGE: u32 = 365 * 24 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Dark,
    System,
}

impl Theme {
    pub fn as_str(self) -> &'static str {
        match self {
            Theme::Light => "light",
            Theme::Dark => "dark",
            Theme::System => "system",
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ThemeForm {
    theme: Theme,
}

/// POST /theme. Nilai selain `light`, `dark`, `system` ditolak otomatis
/// oleh extractor `Form` (HTTP 422), karena tidak cocok dengan enum `Theme`.
pub async fn set(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ThemeForm>,
) -> impl IntoResponse {
    let back = headers
        .get(header::REFERER)
        .and_then(|value| value.to_str().ok())
        .and_then(same_site_path)
        .unwrap_or("/")
        .to_string();

    (
        StatusCode::SEE_OTHER,
        [
            (header::LOCATION, back),
            (
                header::SET_COOKIE,
                theme_cookie(form.theme, state.secure_cookies),
            ),
        ],
    )
}

/// Isi header `Set-Cookie`. Sengaja tanpa `HttpOnly` karena JavaScript
/// perlu membacanya; isinya pun bukan rahasia.
fn theme_cookie(theme: Theme, secure: bool) -> String {
    let secure = if secure { "; Secure" } else { "" };
    format!(
        "{COOKIE_NAME}={}; Path=/; Max-Age={MAX_AGE}; SameSite=Lax{secure}",
        theme.as_str()
    )
}

/// Mengambil bagian path dari header `Referer`, misalnya
/// `http://localhost:3000/habits?x=1` menjadi `/habits?x=1`.
///
/// Host dari Referer sengaja dibuang dan hanya path lokal yang dipakai,
/// supaya route ini tidak bisa dipakai untuk mengalihkan pengguna ke situs
/// lain (*open redirect*). Path seperti `//situs-lain.com` ditolak karena
/// browser membacanya sebagai alamat situs lain.
fn same_site_path(referer: &str) -> Option<&str> {
    let after_scheme = referer
        .strip_prefix("https://")
        .or_else(|| referer.strip_prefix("http://"))?;
    let path = &after_scheme[after_scheme.find('/')?..];
    let is_local = path.starts_with('/') && !path.starts_with("//") && !path.starts_with("/\\");
    is_local.then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn referer_path_is_extracted() {
        assert_eq!(
            same_site_path("http://localhost:3000/habits"),
            Some("/habits")
        );
        assert_eq!(
            same_site_path("https://rutin.onrender.com/habits/3?a=1"),
            Some("/habits/3?a=1")
        );
        assert_eq!(same_site_path("http://localhost:3000/"), Some("/"));
    }

    #[test]
    fn unsafe_or_odd_referers_are_rejected() {
        assert_eq!(same_site_path("http://localhost:3000"), None); // tanpa path
        assert_eq!(same_site_path("http://localhost:3000//evil.com"), None);
        assert_eq!(same_site_path("http://localhost:3000/\\evil.com"), None);
        assert_eq!(same_site_path("javascript:alert(1)"), None);
        assert_eq!(same_site_path("/habits"), None); // bukan URL lengkap
    }

    #[test]
    fn cookie_has_expected_attributes() {
        assert_eq!(
            theme_cookie(Theme::Dark, false),
            "rutin_theme=dark; Path=/; Max-Age=31536000; SameSite=Lax"
        );
        assert!(theme_cookie(Theme::Light, true).ends_with("; Secure"));
    }
}
