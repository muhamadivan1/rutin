//! Integration test REST API (`/api/v1`) dan halaman token (`/settings/tokens`).

mod common;

use axum::http::{StatusCode, header};
use chrono::Datelike;
use common::{TestClient, TestResponse};
use rutin::db::{api_tokens, users};
use rutin::domain::schedule::{WEEK, weekday_code};
use rutin::domain::time;
use serde_json::{Value, json};

fn body(response: &TestResponse) -> Value {
    serde_json::from_str(&response.body).unwrap_or_else(|_| panic!("bukan JSON: {}", response.body))
}

/// Pengguna terdaftar + token API miliknya.
async fn setup(email: &str) -> (TestClient, String) {
    let mut client = TestClient::new().await;
    client.register(email, "rahasia123").await;
    let user = users::find_by_email(&client.pool, email)
        .await
        .unwrap()
        .unwrap();
    let (_, token) = api_tokens::create(&client.pool, user.id, "test")
        .await
        .unwrap();
    (client, token)
}

async fn create_habit(client: &mut TestClient, token: &str, json: Value) -> TestResponse {
    client
        .api(
            "POST",
            "/api/v1/habits",
            Some(token),
            Some(&json.to_string()),
        )
        .await
}

/// Kode hari yang **bukan** hari ini, supaya habit tidak terjadwal hari ini.
fn not_today() -> &'static str {
    let today = time::today().weekday();
    WEEK.iter()
        .copied()
        .find(|day| *day != today)
        .map(weekday_code)
        .unwrap()
}

// ======================= Autentikasi =======================

#[tokio::test]
async fn requests_without_valid_token_are_rejected() {
    let (mut client, token) = setup("ivan@example.com").await;

    for bad in [
        None,
        Some("salah"),
        Some(&*format!("rutin_{}", "0".repeat(64))),
    ] {
        let response = client.api("GET", "/api/v1/habits", bad, None).await;
        assert_eq!(response.status, StatusCode::UNAUTHORIZED, "{bad:?}");
        assert_eq!(response.headers[header::WWW_AUTHENTICATE], "Bearer");
        assert_eq!(body(&response)["error"]["code"], "unauthorized");
    }

    let response = client
        .api("GET", "/api/v1/habits", Some(&token), None)
        .await;
    assert_eq!(response.status, StatusCode::OK);
}

#[tokio::test]
async fn session_cookie_alone_does_not_open_the_api() {
    // Client ini sudah login di web (punya cookie session), tapi tanpa token.
    let (mut client, _) = setup("ivan@example.com").await;
    assert!(client.session_id().is_some());
    let response = client.api("GET", "/api/v1/me", None, None).await;
    assert_eq!(response.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn me_returns_owner_without_password_hash() {
    let (mut client, token) = setup("ivan@example.com").await;
    let response = client.api("GET", "/api/v1/me", Some(&token), None).await;
    assert_eq!(response.status, StatusCode::OK);
    let me = body(&response);
    assert_eq!(me["email"], "ivan@example.com");
    assert_eq!(me["display_name"], "Ivan");
    assert!(me.get("password_hash").is_none());
}

#[tokio::test]
async fn using_a_token_records_last_used_time() {
    let (mut client, token) = setup("ivan@example.com").await;
    let user = users::find_by_email(&client.pool, "ivan@example.com")
        .await
        .unwrap()
        .unwrap();
    let before = api_tokens::list_for_user(&client.pool, user.id)
        .await
        .unwrap();
    assert!(before[0].last_used_at.is_none());

    client.api("GET", "/api/v1/me", Some(&token), None).await;
    let after = api_tokens::list_for_user(&client.pool, user.id)
        .await
        .unwrap();
    assert!(after[0].last_used_at.is_some());
}

// ======================= CRUD habit =======================

#[tokio::test]
async fn habit_crud_round_trip() {
    let (mut client, token) = setup("ivan@example.com").await;

    let created = create_habit(
        &mut client,
        &token,
        json!({"name": "Olahraga", "icon": "🏃", "color": "blue", "days": ["mon", "wed", "fri"]}),
    )
    .await;
    assert_eq!(created.status, StatusCode::CREATED);
    let habit = body(&created);
    let id = habit["id"].as_i64().unwrap();
    assert_eq!(
        created.location.as_deref(),
        Some(&*format!("/api/v1/habits/{id}"))
    );
    assert_eq!(habit["name"], "Olahraga");
    assert_eq!(habit["days"], json!(["mon", "wed", "fri"]));
    assert_eq!(habit["daily"], false);
    assert_eq!(habit["current_streak"], 0);

    let list = client
        .api("GET", "/api/v1/habits", Some(&token), None)
        .await;
    assert_eq!(body(&list).as_array().unwrap().len(), 1);

    let url = format!("/api/v1/habits/{id}");
    let shown = client.api("GET", &url, Some(&token), None).await;
    assert_eq!(body(&shown)["color"], "blue");

    // PUT mengganti seluruh isi: field yang tidak dikirim kembali ke bawaan.
    let updated = client
        .api("PUT", &url, Some(&token), Some(r#"{"name": "Lari pagi"}"#))
        .await;
    assert_eq!(updated.status, StatusCode::OK);
    let habit = body(&updated);
    assert_eq!(habit["name"], "Lari pagi");
    assert_eq!(habit["daily"], true);
    assert_eq!(habit["color"], "green");
    assert_eq!(habit["schedule_label"], "Setiap hari");

    let deleted = client.api("DELETE", &url, Some(&token), None).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    assert!(deleted.body.is_empty());

    let gone = client.api("GET", &url, Some(&token), None).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    assert_eq!(body(&gone)["error"]["code"], "not_found");
}

#[tokio::test]
async fn invalid_habit_reports_errors_per_field() {
    let (mut client, token) = setup("ivan@example.com").await;
    let response = create_habit(
        &mut client,
        &token,
        json!({"name": "  ", "color": "pink", "icon": "<script>", "days": []}),
    )
    .await;
    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    let error = &body(&response)["error"];
    assert_eq!(error["code"], "validation_failed");
    for field in ["name", "color", "icon", "days"] {
        assert!(error["fields"][field].is_string(), "{field}");
    }
}

#[tokio::test]
async fn malformed_requests_get_json_errors() {
    let (mut client, token) = setup("ivan@example.com").await;

    let broken = client
        .api("POST", "/api/v1/habits", Some(&token), Some("{nama"))
        .await;
    assert_eq!(broken.status, StatusCode::BAD_REQUEST);
    assert_eq!(body(&broken)["error"]["code"], "bad_request");

    let unknown_field = create_habit(&mut client, &token, json!({"name": "A", "warna": "x"})).await;
    assert_eq!(unknown_field.status, StatusCode::UNPROCESSABLE_ENTITY);

    let no_content_type = client
        .api("POST", "/api/v1/habits", Some(&token), None)
        .await;
    assert_eq!(no_content_type.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(body(&no_content_type)["error"]["code"], "bad_request");

    let bad_id = client
        .api("GET", "/api/v1/habits/abc", Some(&token), None)
        .await;
    assert_eq!(bad_id.status, StatusCode::BAD_REQUEST);

    let unknown_url = client.api("GET", "/api/v2/apa", Some(&token), None).await;
    assert_eq!(unknown_url.status, StatusCode::NOT_FOUND);
    assert_eq!(body(&unknown_url)["error"]["code"], "not_found");
}

#[tokio::test]
async fn other_users_habits_are_invisible() {
    let (mut ivan, ivan_token) = setup("ivan@example.com").await;
    let created = create_habit(&mut ivan, &ivan_token, json!({"name": "Rahasia"})).await;
    let url = format!("/api/v1/habits/{}", body(&created)["id"]);

    let budi = users::create(&ivan.pool, "budi@example.com", "Budi", "hash")
        .await
        .unwrap();
    let (_, budi_token) = api_tokens::create(&ivan.pool, budi.id, "budi")
        .await
        .unwrap();
    let t = Some(budi_token.as_str());

    assert_eq!(
        ivan.api("GET", &url, t, None).await.status,
        StatusCode::NOT_FOUND
    );
    let put = ivan
        .api("PUT", &url, t, Some(r#"{"name": "Diretas"}"#))
        .await;
    assert_eq!(put.status, StatusCode::NOT_FOUND);
    let checkin = ivan
        .api("PUT", &format!("{url}/checkins/today"), t, None)
        .await;
    assert_eq!(checkin.status, StatusCode::NOT_FOUND);
    assert_eq!(
        ivan.api("DELETE", &url, t, None).await.status,
        StatusCode::NOT_FOUND
    );

    let list = ivan.api("GET", "/api/v1/habits", t, None).await;
    assert_eq!(body(&list), json!([]));
    let still_there = ivan.api("GET", &url, Some(&ivan_token), None).await;
    assert_eq!(body(&still_there)["name"], "Rahasia");
}

// ======================= Check-in =======================

#[tokio::test]
async fn check_in_today_is_idempotent_and_undoable() {
    let (mut client, token) = setup("ivan@example.com").await;
    let created = create_habit(&mut client, &token, json!({"name": "Membaca"})).await;
    let id = body(&created)["id"].as_i64().unwrap();
    let today_url = format!("/api/v1/habits/{id}/checkins/today");

    for _ in 0..2 {
        let response = client.api("PUT", &today_url, Some(&token), None).await;
        assert_eq!(response.status, StatusCode::OK);
        let habit = body(&response);
        assert_eq!(habit["done_today"], true);
        assert_eq!(habit["current_streak"], 1);
        assert_eq!(habit["total_checkins"], 1);
    }

    let history = client
        .api(
            "GET",
            &format!("/api/v1/habits/{id}/checkins"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(
        body(&history),
        json!({"habit_id": id, "dates": [time::today().to_string()]})
    );

    let stats = body(&client.api("GET", "/api/v1/stats", Some(&token), None).await);
    assert_eq!(stats["today"]["done"], 1);
    assert_eq!(stats["today"]["total"], 1);
    assert_eq!(stats["today"]["percent"], 100);
    assert_eq!(stats["total_checkins"], 1);
    assert_eq!(stats["best_streak"], 1);

    for _ in 0..2 {
        let response = client.api("DELETE", &today_url, Some(&token), None).await;
        assert_eq!(response.status, StatusCode::OK);
        assert_eq!(body(&response)["done_today"], false);
    }
}

#[tokio::test]
async fn unscheduled_habit_cannot_be_checked_in() {
    let (mut client, token) = setup("ivan@example.com").await;
    let created = create_habit(
        &mut client,
        &token,
        json!({"name": "Mingguan", "days": [not_today()]}),
    )
    .await;
    let habit = body(&created);
    assert_eq!(habit["scheduled_today"], false);

    let response = client
        .api(
            "PUT",
            &format!("/api/v1/habits/{}/checkins/today", habit["id"]),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body(&response)["error"]["code"], "unprocessable");
}

// ======================= Dokumentasi =======================

#[tokio::test]
async fn openapi_document_and_docs_page_are_public() {
    let mut client = TestClient::new().await;

    let doc = client.get("/api/openapi.json").await;
    assert_eq!(doc.status, StatusCode::OK);
    let doc = body(&doc);
    assert!(doc["openapi"].as_str().unwrap().starts_with("3."));
    assert_eq!(doc["info"]["title"], "Rutin API");
    assert!(doc["paths"]["/api/v1/habits/{id}/checkins/today"]["put"].is_object());
    assert_eq!(
        doc["components"]["securitySchemes"]["bearer"]["scheme"],
        "bearer"
    );
    assert!(doc["components"]["schemas"]["HabitResponse"].is_object());

    let page = client.get("/api/docs").await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("swagger-ui"));
    assert!(page.body.contains("/api/openapi.json"));
}

// ======================= Halaman token =======================

#[tokio::test]
async fn token_page_requires_login() {
    let mut client = TestClient::new().await;
    let response = client.get("/settings/tokens").await;
    assert_eq!(response.location.as_deref(), Some("/login"));
}

/// Mengambil token dari halaman balasan (isi elemen `#new-token`).
fn shown_token(page: &str) -> String {
    let element = page
        .find("id=\"new-token\"")
        .expect("token tampil di halaman");
    let start = element + page[element..].find("rutin_").unwrap();
    page[start..start + 6 + 64].to_string()
}

#[tokio::test]
async fn token_is_shown_once_and_works_until_revoked() {
    let mut client = TestClient::new().await;
    client.register("ivan@example.com", "rahasia123").await;

    let created = client
        .post_form("/settings/tokens", &[("name", "Skrip harian")])
        .await;
    assert_eq!(created.status, StatusCode::OK);
    assert_eq!(created.headers[header::CACHE_CONTROL], "no-store");
    let token = shown_token(&created.body);

    let me = client.api("GET", "/api/v1/me", Some(&token), None).await;
    assert_eq!(me.status, StatusCode::OK);

    // Setelah itu token asli tidak pernah tampil lagi, hanya awalannya.
    let list = client.get("/settings/tokens").await;
    assert!(list.body.contains("Skrip harian"));
    assert!(list.body.contains(&token[..12]));
    assert!(!list.body.contains(&token));

    let user = users::find_by_email(&client.pool, "ivan@example.com")
        .await
        .unwrap()
        .unwrap();
    let id = api_tokens::list_for_user(&client.pool, user.id)
        .await
        .unwrap()[0]
        .id;
    let revoked = client
        .post_form(&format!("/settings/tokens/{id}/delete"), &[])
        .await;
    assert_eq!(revoked.location.as_deref(), Some("/settings/tokens"));

    let me = client.api("GET", "/api/v1/me", Some(&token), None).await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn token_name_is_validated_and_count_is_limited() {
    let mut client = TestClient::new().await;
    client.register("ivan@example.com", "rahasia123").await;

    let blank = client
        .post_form("/settings/tokens", &[("name", "  ")])
        .await;
    assert_eq!(blank.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(blank.body.contains("Nama token wajib diisi."));

    for i in 0..api_tokens::MAX_PER_USER {
        let response = client
            .post_form("/settings/tokens", &[("name", &format!("token {i}"))])
            .await;
        assert_eq!(response.status, StatusCode::OK);
    }
    let over = client
        .post_form("/settings/tokens", &[("name", "lagi")])
        .await;
    assert_eq!(over.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(over.body.contains("Maksimal 10 token"));
}

#[tokio::test]
async fn cannot_revoke_someone_elses_token() {
    let (ivan, _) = setup("ivan@example.com").await;
    let ivan_user = users::find_by_email(&ivan.pool, "ivan@example.com")
        .await
        .unwrap()
        .unwrap();
    let id = api_tokens::list_for_user(&ivan.pool, ivan_user.id)
        .await
        .unwrap()[0]
        .id;

    let mut budi = ivan.fork_without_cookies();
    budi.register("budi@example.com", "rahasia123").await;
    let response = budi
        .post_form(&format!("/settings/tokens/{id}/delete"), &[])
        .await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);
    assert_eq!(
        api_tokens::count_for_user(&ivan.pool, ivan_user.id)
            .await
            .unwrap(),
        1
    );
}
