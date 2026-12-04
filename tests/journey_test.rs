//! Satu skenario lengkap dari sudut pandang pengguna, dari daftar sampai
//! logout. Test lain menguji tiap fitur terpisah; test ini memastikan
//! semuanya tersambung.

mod common;

use axum::http::StatusCode;
use common::TestClient;

#[tokio::test]
async fn new_user_builds_a_habit_and_checks_in() {
    let mut client = TestClient::new().await;

    // 1. Daftar, langsung login dan masuk dashboard kosong.
    let response = client.register("ivan@example.com", "rahasia123").await;
    assert_eq!(response.location.as_deref(), Some("/"));
    assert!(client.get("/").await.body.contains("Belum ada habit"));

    // 2. Buat habit harian.
    let response = client
        .post_form(
            "/habits",
            &[
                ("name", "Minum air 8 gelas"),
                ("icon", "💧"),
                ("color", "blue"),
                ("frequency", "daily"),
            ],
        )
        .await;
    assert_eq!(response.location.as_deref(), Some("/habits"));
    let list = client.get("/habits").await;
    assert!(list.body.contains("berhasil dibuat"));
    let id: i64 = sqlx::query_scalar("SELECT id FROM habits")
        .fetch_one(&client.pool)
        .await
        .unwrap();

    // 3. Dashboard menampilkannya sebagai belum selesai.
    let dashboard = client.get("/").await;
    assert!(dashboard.body.contains("Minum air 8 gelas"));
    assert!(dashboard.body.contains("0</strong> dari 1 selesai"));

    // 4. Check-in lewat HTMX.
    let response = client.post_htmx(&format!("/habits/{id}/checkin")).await;
    assert_eq!(response.status, StatusCode::OK);
    assert!(response.body.contains("data-current-streak=\"1\""));

    // 5. Halaman detail mencatatnya.
    let detail = client.get(&format!("/habits/{id}")).await;
    assert!(detail.body.contains("data-stat=\"total-checkins\">1<"));
    assert_eq!(detail.body.matches("data-state=\"done\"").count(), 1);

    // 6. Logout: halaman kembali tertutup.
    let response = client.post_form("/logout", &[]).await;
    assert_eq!(response.location.as_deref(), Some("/login"));
    assert_eq!(client.get("/").await.location.as_deref(), Some("/login"));
}
