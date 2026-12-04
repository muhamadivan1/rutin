//! Integration test pilihan tema (`POST /theme`) dan pemasangannya di halaman.

mod common;

use axum::http::{StatusCode, header};
use common::{TestClient, TestResponse};

fn set_cookie(response: &TestResponse) -> &str {
    response.headers[header::SET_COOKIE].to_str().unwrap()
}

#[tokio::test]
async fn choosing_dark_sets_cookie_and_returns_to_previous_page() {
    let mut client = TestClient::new().await;
    let response = client
        .post_form_with_header(
            "/theme",
            &[("theme", "dark")],
            ("Referer", "http://localhost:3000/login"),
        )
        .await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.location.as_deref(), Some("/login"));
    assert_eq!(
        set_cookie(&response),
        "rutin_theme=dark; Path=/; Max-Age=31536000; SameSite=Lax"
    );
}

#[tokio::test]
async fn all_three_choices_are_accepted() {
    let mut client = TestClient::new().await;
    for theme in ["light", "dark", "system"] {
        let response = client.post_form("/theme", &[("theme", theme)]).await;
        assert_eq!(response.status, StatusCode::SEE_OTHER, "{theme}");
        assert!(set_cookie(&response).starts_with(&format!("rutin_theme={theme};")));
    }
}

#[tokio::test]
async fn unknown_theme_is_rejected() {
    let mut client = TestClient::new().await;
    let response = client.post_form("/theme", &[("theme", "pink")]).await;
    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(!response.headers.contains_key(header::SET_COOKIE));
}

#[tokio::test]
async fn missing_or_foreign_referer_goes_home() {
    let mut client = TestClient::new().await;

    let response = client.post_form("/theme", &[("theme", "light")]).await;
    assert_eq!(response.location.as_deref(), Some("/"));

    // Open redirect dicegah: host lain dibuang, "//..." ditolak.
    let response = client
        .post_form_with_header(
            "/theme",
            &[("theme", "light")],
            ("Referer", "http://localhost:3000//evil.example"),
        )
        .await;
    assert_eq!(response.location.as_deref(), Some("/"));

    let response = client
        .post_form_with_header(
            "/theme",
            &[("theme", "light")],
            ("Referer", "https://evil.example/habits"),
        )
        .await;
    assert_eq!(response.location.as_deref(), Some("/habits"));
}

#[tokio::test]
async fn secure_flag_follows_configuration() {
    let mut client = TestClient::with_secure_cookies(true).await;
    let response = client.post_form("/theme", &[("theme", "dark")]).await;
    assert!(set_cookie(&response).ends_with("; Secure"));
}

#[tokio::test]
async fn pages_include_theme_script_and_picker() {
    let mut client = TestClient::new().await;
    let login = client.get("/login").await;
    assert!(login.body.contains("rutin_theme"), "script tema di <head>");
    assert!(
        login.body.contains("action=\"/theme\""),
        "pilihan tema di halaman login"
    );

    client.register("ivan@example.com", "rahasia123").await;
    let dashboard = client.get("/").await;
    assert!(dashboard.body.contains("action=\"/theme\""));
    for value in ["light", "dark", "system"] {
        assert!(dashboard.body.contains(&format!("value=\"{value}\"")));
    }
}
