//! Integration test ekspor CSV (`GET /export.csv`).

mod common;

use axum::http::{StatusCode, header};
use chrono::{Days, NaiveDate};
use common::TestClient;
use rutin::db::checkins;
use rutin::domain::time;

const PASSWORD: &str = "rahasia123";

async fn logged_in(email: &str) -> TestClient {
    let mut client = TestClient::new().await;
    client.register(email, PASSWORD).await;
    client
}

async fn create_daily_habit(client: &mut TestClient, name: &str) -> i64 {
    let response = client
        .post_form(
            "/habits",
            &[
                ("name", name),
                ("icon", "📚"),
                ("color", "blue"),
                ("frequency", "daily"),
            ],
        )
        .await;
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{response:?}");
    sqlx::query_scalar("SELECT id FROM habits WHERE name = ?")
        .bind(name)
        .fetch_one(&client.pool)
        .await
        .unwrap()
}

fn days_ago(days: u64) -> NaiveDate {
    time::today().checked_sub_days(Days::new(days)).unwrap()
}

/// Isi CSV tanpa BOM, per baris.
fn csv_lines(body: &str) -> Vec<String> {
    body.trim_start_matches('\u{feff}')
        .lines()
        .map(str::to_string)
        .collect()
}

#[tokio::test]
async fn export_downloads_csv_with_checkins() {
    let mut client = logged_in("ivan@example.com").await;
    let id = create_daily_habit(&mut client, "Membaca").await;
    checkins::insert(&client.pool, id, days_ago(1))
        .await
        .unwrap();
    checkins::insert(&client.pool, id, days_ago(3))
        .await
        .unwrap();

    let response = client.get("/export.csv").await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.headers[header::CONTENT_TYPE],
        "text/csv; charset=utf-8"
    );
    let disposition = response.headers[header::CONTENT_DISPOSITION]
        .to_str()
        .unwrap();
    let expected = format!(
        "attachment; filename=\"rutin-checkin-{}.csv\"",
        time::today()
    );
    assert_eq!(disposition, expected);
    assert_eq!(response.headers[header::CACHE_CONTROL], "no-store");

    assert!(
        response.body.starts_with('\u{feff}'),
        "harus diawali BOM UTF-8"
    );
    let lines = csv_lines(&response.body);
    assert_eq!(lines[0], "tanggal,hari,habit,ikon,jadwal");
    assert_eq!(lines.len(), 3);
    // Urut dari yang paling lama.
    assert!(lines[1].starts_with(&days_ago(3).to_string()), "{lines:?}");
    assert!(lines[2].starts_with(&days_ago(1).to_string()), "{lines:?}");
    assert!(lines[1].contains(",Membaca,📚,Setiap hari"), "{lines:?}");
}

#[tokio::test]
async fn export_contains_only_own_checkins() {
    let mut ivan = logged_in("ivan@example.com").await;
    let ivan_habit = create_daily_habit(&mut ivan, "Punya Ivan").await;
    checkins::insert(&ivan.pool, ivan_habit, days_ago(1))
        .await
        .unwrap();

    let mut budi = ivan.fork_without_cookies();
    budi.register("budi@example.com", PASSWORD).await;
    let budi_habit = create_daily_habit(&mut budi, "Punya Budi").await;
    checkins::insert(&budi.pool, budi_habit, days_ago(1))
        .await
        .unwrap();

    let body = budi.get("/export.csv").await.body;
    assert!(body.contains("Punya Budi"));
    assert!(!body.contains("Punya Ivan"));
}

#[tokio::test]
async fn formula_in_habit_name_is_neutralized() {
    let mut client = logged_in("ivan@example.com").await;
    let id = create_daily_habit(&mut client, "=HYPERLINK(\"http://contoh.test\")").await;
    checkins::insert(&client.pool, id, days_ago(1))
        .await
        .unwrap();

    let body = client.get("/export.csv").await.body;
    // Diberi awalan ' dan, karena ada tanda kutip, dibungkus kutip ganda.
    assert!(
        body.contains(r#""'=HYPERLINK(""http://contoh.test"")""#),
        "{body}"
    );
}

#[tokio::test]
async fn empty_export_has_only_header() {
    let mut client = logged_in("ivan@example.com").await;
    let response = client.get("/export.csv").await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        csv_lines(&response.body),
        vec!["tanggal,hari,habit,ikon,jadwal"]
    );
}

#[tokio::test]
async fn guest_cannot_export() {
    let mut client = TestClient::new().await;
    let response = client.get("/export.csv").await;
    assert_eq!(response.location.as_deref(), Some("/login"));
}

#[tokio::test]
async fn export_button_shown_only_when_there_are_habits() {
    let mut client = logged_in("ivan@example.com").await;
    assert!(!client.get("/habits").await.body.contains("/export.csv"));

    create_daily_habit(&mut client, "Membaca").await;
    assert!(
        client
            .get("/habits")
            .await
            .body
            .contains("href=\"/export.csv\"")
    );
}
