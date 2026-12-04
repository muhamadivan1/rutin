//! Integration test check-in harian (HTMX dan form biasa) serta streak.

mod common;

use axum::http::StatusCode;
use chrono::{Datelike, Days};
use common::{TestClient, TestResponse};
use rutin::db::checkins;
use rutin::domain::schedule::weekday_code;
use rutin::domain::time;

const PASSWORD: &str = "rahasia123";

async fn logged_in() -> TestClient {
    let mut client = TestClient::new().await;
    client.register("ivan@example.com", PASSWORD).await;
    client
}

/// Membuat habit lalu mengembalikan id-nya.
async fn create_habit(client: &mut TestClient, name: &str, days: &[&str]) -> i64 {
    let mut fields = vec![("name", name), ("icon", "💧"), ("color", "blue")];
    if days.is_empty() {
        fields.push(("frequency", "daily"));
    } else {
        fields.push(("frequency", "custom"));
        fields.extend(days.iter().map(|day| ("days", *day)));
    }
    let response = client.post_form("/habits", &fields).await;
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{response:?}");

    sqlx::query_scalar("SELECT id FROM habits WHERE name = ?")
        .bind(name)
        .fetch_one(&client.pool)
        .await
        .unwrap()
}

async fn checkin_count(client: &TestClient) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM checkins")
        .fetch_one(&client.pool)
        .await
        .unwrap()
}

fn streak_attr(value: u32) -> String {
    format!("data-current-streak=\"{value}\"")
}

fn assert_ok(response: &TestResponse) {
    assert_eq!(response.status, StatusCode::OK, "{response:?}");
}

#[tokio::test]
async fn htmx_checkin_returns_updated_row_and_progress() {
    let mut client = logged_in().await;
    let id = create_habit(&mut client, "Minum air", &[]).await;

    let response = client.post_htmx(&format!("/habits/{id}/checkin")).await;
    assert_ok(&response);

    // Hanya potongan HTML, bukan halaman penuh.
    assert!(!response.body.contains("<html"));
    assert!(response.body.contains(&format!("id=\"habit-{id}\"")));
    assert!(response.body.contains("data-done=\"true\""));
    assert!(response.body.contains(&streak_attr(1)));
    assert!(response.body.contains("Batalkan check-in Minum air"));
    // Bar progres ikut dikirim sebagai out-of-band swap.
    assert!(response.body.contains("hx-swap-oob=\"true\""));
    assert!(response.body.contains("Semua habit hari ini selesai"));

    let stored = checkins::dates_for_habit(&client.pool, id).await.unwrap();
    assert!(stored.contains(&time::today()));
}

#[tokio::test]
async fn checkin_twice_is_idempotent() {
    let mut client = logged_in().await;
    let id = create_habit(&mut client, "Minum air", &[]).await;

    client.post_htmx(&format!("/habits/{id}/checkin")).await;
    let second = client.post_htmx(&format!("/habits/{id}/checkin")).await;

    assert_ok(&second);
    assert!(second.body.contains(&streak_attr(1)));
    assert_eq!(checkin_count(&client).await, 1);
}

#[tokio::test]
async fn undo_removes_todays_checkin() {
    let mut client = logged_in().await;
    let id = create_habit(&mut client, "Minum air", &[]).await;
    client.post_htmx(&format!("/habits/{id}/checkin")).await;

    let response = client
        .post_htmx(&format!("/habits/{id}/checkin/undo"))
        .await;
    assert_ok(&response);
    assert!(response.body.contains("data-done=\"false\""));
    assert!(response.body.contains(&streak_attr(0)));
    assert!(response.body.contains("Tandai selesai Minum air"));
    assert_eq!(checkin_count(&client).await, 0);
}

#[tokio::test]
async fn plain_form_post_redirects_to_dashboard() {
    let mut client = logged_in().await;
    let id = create_habit(&mut client, "Minum air", &[]).await;

    let response = client
        .post_form(&format!("/habits/{id}/checkin"), &[])
        .await;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.location.as_deref(), Some("/"));
    assert_eq!(checkin_count(&client).await, 1);

    let dashboard = client.get("/").await;
    assert!(dashboard.body.contains("data-done=\"true\""));
    assert!(dashboard.body.contains("1</strong> dari 1 selesai"));
}

#[tokio::test]
async fn cannot_check_in_on_unscheduled_day() {
    let mut client = logged_in().await;
    let tomorrow = time::today().weekday().succ();
    let id = create_habit(&mut client, "Besok saja", &[weekday_code(tomorrow)]).await;

    let response = client.post_htmx(&format!("/habits/{id}/checkin")).await;
    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(checkin_count(&client).await, 0);
}

#[tokio::test]
async fn cannot_check_in_other_users_habit() {
    let mut ivan = logged_in().await;
    let id = create_habit(&mut ivan, "Punya Ivan", &[]).await;

    let mut budi = ivan.fork_without_cookies();
    budi.register("budi@example.com", PASSWORD).await;

    assert_eq!(
        budi.post_htmx(&format!("/habits/{id}/checkin"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(checkin_count(&ivan).await, 0);
}

#[tokio::test]
async fn guest_htmx_request_gets_hx_redirect() {
    let mut client = TestClient::new().await;

    let htmx = client.post_htmx("/habits/1/checkin").await;
    assert_eq!(htmx.status, StatusCode::UNAUTHORIZED);
    assert_eq!(htmx.headers["hx-redirect"], "/login");

    let plain = client.post_form("/habits/1/checkin", &[]).await;
    assert_eq!(plain.location.as_deref(), Some("/login"));
}

#[tokio::test]
async fn dashboard_shows_streak_from_previous_days() {
    let mut client = logged_in().await;
    let id = create_habit(&mut client, "Membaca", &[]).await;
    let today = time::today();

    // Kemarin dan lusa kemarin sudah selesai (dimasukkan langsung ke database).
    for days_ago in [1, 2] {
        let date = today.checked_sub_days(Days::new(days_ago)).unwrap();
        checkins::insert(&client.pool, id, date).await.unwrap();
    }

    // Hari ini belum check-in: streak 2, belum putus.
    let dashboard = client.get("/").await;
    assert!(dashboard.body.contains(&streak_attr(2)));
    assert!(dashboard.body.contains("0</strong> dari 1 selesai"));

    // Setelah check-in hari ini: streak 3.
    let response = client.post_htmx(&format!("/habits/{id}/checkin")).await;
    assert!(response.body.contains(&streak_attr(3)));
    assert!(response.body.contains("Terbaik 3"));

    // Daftar habit juga menampilkan streak.
    let list = client.get("/habits").await;
    assert!(list.body.contains("🔥 3"));
}

#[tokio::test]
async fn progress_counts_only_habits_scheduled_today() {
    let mut client = logged_in().await;
    let today_code = weekday_code(time::today().weekday());
    let tomorrow_code = weekday_code(time::today().weekday().succ());

    let a = create_habit(&mut client, "A", &[]).await;
    create_habit(&mut client, "B", &[today_code]).await;
    create_habit(&mut client, "C", &[tomorrow_code]).await;

    let response = client.post_htmx(&format!("/habits/{a}/checkin")).await;
    // A dan B terjadwal hari ini, C tidak: 1 dari 2.
    assert!(response.body.contains("1</strong> dari 2 selesai"));
    assert!(response.body.contains("aria-valuenow=\"50\""));
}
