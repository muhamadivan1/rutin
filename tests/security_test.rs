//! Integration test keamanan session: atribut cookie, rotasi id saat
//! login, dan cookie lama yang tidak berlaku lagi setelah logout.

mod common;

use axum::http::{StatusCode, header};
use common::{TestClient, TestResponse};

const PASSWORD: &str = "rahasia123";

/// Atribut cookie session dari header `Set-Cookie`, huruf kecil,
/// misalnya `["httponly", "samesite=lax", "path=/"]`.
fn session_cookie_attributes(response: &TestResponse) -> Vec<String> {
    let raw = response
        .headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|value| value.starts_with("rutin_session="))
        .expect("response harus mengirim cookie session");
    raw.split(';')
        .skip(1) // bagian pertama adalah nama=nilai
        .map(|attribute| attribute.trim().to_lowercase())
        .collect()
}

async fn login(client: &mut TestClient, email: &str) -> TestResponse {
    client
        .post_form("/login", &[("email", email), ("password", PASSWORD)])
        .await
}

#[tokio::test]
async fn session_cookie_is_http_only_and_same_site_lax() {
    let mut client = TestClient::new().await;
    let response = client.register("ivan@example.com", PASSWORD).await;

    let attributes = session_cookie_attributes(&response);
    for expected in ["httponly", "samesite=lax", "path=/"] {
        assert!(attributes.iter().any(|a| a == expected), "{attributes:?}");
    }
    // SESSION_SECURE=false (pengembangan lokal lewat http).
    assert!(!attributes.iter().any(|a| a == "secure"), "{attributes:?}");
}

#[tokio::test]
async fn secure_flag_follows_configuration() {
    let mut client = TestClient::with_secure_cookies(true).await;
    let response = client.register("ivan@example.com", PASSWORD).await;

    let attributes = session_cookie_attributes(&response);
    assert!(attributes.iter().any(|a| a == "secure"), "{attributes:?}");
}

#[tokio::test]
async fn login_issues_a_new_session_id() {
    let mut client = TestClient::new().await;
    client.register("ivan@example.com", PASSWORD).await;
    let first = client.session_id().map(str::to_owned);
    assert!(first.is_some());

    client.post_form("/logout", &[]).await;
    let response = login(&mut client, "ivan@example.com").await;
    assert_eq!(response.status, StatusCode::SEE_OTHER);

    // Mencegah session fixation: id lama tidak dipakai ulang.
    assert!(client.session_id().is_some());
    assert_ne!(client.session_id().map(str::to_owned), first);
}

#[tokio::test]
async fn old_cookie_is_useless_after_logout() {
    let mut ivan = TestClient::new().await;
    ivan.register("ivan@example.com", PASSWORD).await;

    // Seseorang menyalin cookie Ivan...
    let mut copied = ivan.clone_with_cookies();
    assert_eq!(copied.get("/").await.status, StatusCode::OK);

    // ...lalu Ivan logout. Session dihapus di server, cookie salinan ikut mati.
    ivan.post_form("/logout", &[]).await;
    let response = copied.get("/").await;
    assert_eq!(response.location.as_deref(), Some("/login"));
}

#[tokio::test]
async fn forged_session_cookie_is_rejected() {
    let mut client = TestClient::new().await;
    client.register("ivan@example.com", PASSWORD).await;

    let mut forged = client.fork_without_cookies();
    let response = forged
        .get_with_cookie("/", "rutin_session=bukan-session-asli")
        .await;
    assert_eq!(response.location.as_deref(), Some("/login"));
}
