//! Integration test registrasi, login, dan logout.

mod common;

use axum::http::StatusCode;
use common::TestClient;

const PASSWORD: &str = "rahasia123";

fn assert_redirect(response: &common::TestResponse, to: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{response:?}");
    assert_eq!(response.location.as_deref(), Some(to));
}

#[tokio::test]
async fn guest_is_redirected_to_login() {
    let mut client = TestClient::new().await;
    assert_redirect(&client.get("/").await, "/login");
}

#[tokio::test]
async fn login_and_register_pages_render() {
    let mut client = TestClient::new().await;

    let login = client.get("/login").await;
    assert_eq!(login.status, StatusCode::OK);
    assert!(login.body.contains("Masuk ke akun Anda"));

    let register = client.get("/register").await;
    assert_eq!(register.status, StatusCode::OK);
    assert!(register.body.contains("Buat akun baru"));
}

#[tokio::test]
async fn register_logs_the_user_in() {
    let mut client = TestClient::new().await;

    assert_redirect(&client.register("ivan@example.com", PASSWORD).await, "/");

    let dashboard = client.get("/").await;
    assert_eq!(dashboard.status, StatusCode::OK);
    assert!(dashboard.body.contains("Halo, Ivan"));
}

#[tokio::test]
async fn password_is_stored_as_argon2_hash() {
    let mut client = TestClient::new().await;
    client.register("ivan@example.com", PASSWORD).await;

    let stored: String = sqlx::query_scalar("SELECT password_hash FROM users")
        .fetch_one(&client.pool)
        .await
        .unwrap();
    assert!(stored.starts_with("$argon2id$"));
    assert!(!stored.contains(PASSWORD));
}

#[tokio::test]
async fn register_with_invalid_data_shows_errors() {
    let mut client = TestClient::new().await;

    let response = client
        .post_form(
            "/register",
            &[
                ("display_name", ""),
                ("email", "bukan-email"),
                ("password", "pendek"),
                ("password_confirmation", "beda"),
            ],
        )
        .await;

    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(response.body.contains("Nama wajib diisi."));
    assert!(response.body.contains("Format email tidak valid."));
    assert!(response.body.contains("Password minimal 8 karakter."));
    assert!(response.body.contains("Konfirmasi password tidak sama."));
    // Input yang sudah diisi dikembalikan, kecuali password.
    assert!(response.body.contains("value=\"bukan-email\""));
    assert!(!response.body.contains("pendek"));
}

#[tokio::test]
async fn duplicate_email_shows_error() {
    let mut client = TestClient::new().await;
    client.register("ivan@example.com", PASSWORD).await;
    client.post_form("/logout", &[]).await;

    let response = client.register("IVAN@example.com", PASSWORD).await;
    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(response.body.contains("Email sudah terdaftar"));
}

#[tokio::test]
async fn logout_then_login_again() {
    let mut client = TestClient::new().await;
    client.register("ivan@example.com", PASSWORD).await;

    assert_redirect(&client.post_form("/logout", &[]).await, "/login");
    assert_redirect(&client.get("/").await, "/login");

    let login = client
        .post_form(
            "/login",
            &[("email", "  Ivan@Example.com "), ("password", PASSWORD)],
        )
        .await;
    assert_redirect(&login, "/");
    assert_eq!(client.get("/").await.status, StatusCode::OK);
}

#[tokio::test]
async fn wrong_password_is_rejected() {
    let mut client = TestClient::new().await;
    client.register("ivan@example.com", PASSWORD).await;
    client.post_form("/logout", &[]).await;

    let response = client
        .post_form(
            "/login",
            &[("email", "ivan@example.com"), ("password", "salah12345")],
        )
        .await;
    assert_eq!(response.status, StatusCode::UNAUTHORIZED);
    assert!(response.body.contains("Email atau password salah."));
    assert_redirect(&client.get("/").await, "/login");
}

#[tokio::test]
async fn unknown_email_gets_the_same_message() {
    let mut client = TestClient::new().await;
    let response = client
        .post_form(
            "/login",
            &[("email", "tidakada@example.com"), ("password", PASSWORD)],
        )
        .await;
    assert_eq!(response.status, StatusCode::UNAUTHORIZED);
    assert!(response.body.contains("Email atau password salah."));
}

#[tokio::test]
async fn logged_in_user_skips_login_and_register_pages() {
    let mut client = TestClient::new().await;
    client.register("ivan@example.com", PASSWORD).await;

    assert_redirect(&client.get("/login").await, "/");
    assert_redirect(&client.get("/register").await, "/");
}

#[tokio::test]
async fn html_in_name_is_escaped() {
    let mut client = TestClient::new().await;
    client
        .post_form(
            "/register",
            &[
                ("display_name", "<script>alert(1)</script>"),
                ("email", "ivan@example.com"),
                ("password", PASSWORD),
                ("password_confirmation", PASSWORD),
            ],
        )
        .await;

    let dashboard = client.get("/").await;
    assert!(!dashboard.body.contains("<script>alert(1)</script>"));
    assert!(
        dashboard.body.contains("&#60;script&#62;") || dashboard.body.contains("&lt;script&gt;")
    );
}
