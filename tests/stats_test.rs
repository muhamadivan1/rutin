//! Integration test halaman detail habit (heatmap) dan statistik dashboard.

mod common;

use axum::http::StatusCode;
use chrono::{Days, NaiveDate};
use common::TestClient;
use rutin::db::checkins;
use rutin::domain::time;

const PASSWORD: &str = "rahasia123";

async fn logged_in() -> TestClient {
    let mut client = TestClient::new().await;
    client.register("ivan@example.com", PASSWORD).await;
    client
}

async fn create_daily_habit(client: &mut TestClient, name: &str) -> i64 {
    let fields = [
        ("name", name),
        ("icon", "📚"),
        ("color", "green"),
        ("frequency", "daily"),
    ];
    let response = client.post_form("/habits", &fields).await;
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

/// Atribut satu kotak heatmap, misalnya `data-date="2026-12-04" data-state="done"`.
fn cell(date: NaiveDate, state: &str) -> String {
    format!("data-date=\"{date}\" data-state=\"{state}\"")
}

fn stat(name: &str, value: &str) -> String {
    format!("data-stat=\"{name}\">{value}<")
}

#[tokio::test]
async fn detail_page_shows_streaks_and_heatmap() {
    let mut client = logged_in().await;
    let id = create_daily_habit(&mut client, "Membaca").await;
    for days in [1, 2] {
        checkins::insert(&client.pool, id, days_ago(days))
            .await
            .unwrap();
    }
    client.post_htmx(&format!("/habits/{id}/checkin")).await;

    let page = client.get(&format!("/habits/{id}")).await;
    assert_eq!(page.status, StatusCode::OK, "{page:?}");
    assert!(page.body.contains("Membaca"));
    assert!(page.body.contains(&stat("current-streak", "🔥 3")));
    assert!(page.body.contains(&stat("longest-streak", "3")));
    assert!(page.body.contains(&stat("total-checkins", "3")));
    // Mulai dilacak dari check-in pertama: 3 dari 3 hari.
    assert!(page.body.contains(&stat("completion", "100%")));

    assert_eq!(page.body.matches("data-state=\"done\"").count(), 3);
    assert!(page.body.contains(&cell(time::today(), "done")));
    assert!(page.body.contains(&cell(days_ago(2), "done")));
    // Sebelum check-in pertama: belum dilacak, bukan terlewat.
    assert!(page.body.contains(&cell(days_ago(3), "untracked")));
    assert!(!page.body.contains("data-state=\"missed\""));
}

#[tokio::test]
async fn heatmap_marks_missed_and_pending_days() {
    let mut client = logged_in().await;
    let id = create_daily_habit(&mut client, "Olahraga").await;
    checkins::insert(&client.pool, id, days_ago(2))
        .await
        .unwrap();

    let page = client.get(&format!("/habits/{id}")).await;
    assert!(page.body.contains(&cell(days_ago(1), "missed")));
    assert!(page.body.contains(&cell(time::today(), "pending")));
    // Hari ini belum terlambat, jadi belum dihitung: 1 dari 2.
    assert!(page.body.contains(&stat("completion", "50%")));
    assert!(page.body.contains("1 dari 2 hari"));
    // Tooltip memakai tanggal berbahasa Indonesia.
    let tooltip = format!("{}: Terlewat", time::format_date_long(days_ago(1)));
    assert!(page.body.contains(&tooltip));
}

#[tokio::test]
async fn heatmap_covers_365_days() {
    let mut client = logged_in().await;
    let id = create_daily_habit(&mut client, "Membaca").await;

    let page = client.get(&format!("/habits/{id}")).await;
    let cells = page.body.matches("data-state=").count();
    let outside = page.body.matches("data-state=\"outside\"").count();
    let future = page.body.matches("data-state=\"future\"").count();
    assert_eq!(cells % 7, 0, "setiap kolom berisi 7 hari");
    assert_eq!(cells - outside - future, 365);
}

#[tokio::test]
async fn detail_page_is_private() {
    let mut ivan = logged_in().await;
    let id = create_daily_habit(&mut ivan, "Punya Ivan").await;

    let mut guest = ivan.fork_without_cookies();
    let response = guest.get(&format!("/habits/{id}")).await;
    assert_eq!(response.location.as_deref(), Some("/login"));

    guest.register("budi@example.com", PASSWORD).await;
    let response = guest.get(&format!("/habits/{id}")).await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);

    let missing = ivan.get("/habits/9999").await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn habit_names_link_to_detail_page() {
    let mut client = logged_in().await;
    let id = create_daily_habit(&mut client, "Membaca").await;
    let link = format!("href=\"/habits/{id}\"");

    assert!(client.get("/habits").await.body.contains(&link));
    assert!(client.get("/").await.body.contains(&link));
}

#[tokio::test]
async fn dashboard_shows_summary_stats() {
    let mut client = logged_in().await;
    let a = create_daily_habit(&mut client, "A").await;
    create_daily_habit(&mut client, "B").await;
    checkins::insert(&client.pool, a, days_ago(1))
        .await
        .unwrap();

    let dashboard = client.get("/").await;
    assert!(dashboard.body.contains("id=\"dashboard-stats\""));
    assert!(dashboard.body.contains(&stat("total-checkins", "1")));
    assert!(dashboard.body.contains(&stat("best-streak", "🔥 1")));
}

#[tokio::test]
async fn checkin_updates_dashboard_stats_out_of_band() {
    let mut client = logged_in().await;
    let a = create_daily_habit(&mut client, "A").await;
    create_daily_habit(&mut client, "B").await;

    let response = client.post_htmx(&format!("/habits/{a}/checkin")).await;
    assert!(
        response
            .body
            .contains("id=\"dashboard-stats\" hx-swap-oob=\"true\"")
    );
    // Habit baru dibuat hari ini: hanya A yang sudah jatuh tempo (dan selesai).
    assert!(response.body.contains(&stat("week-percent", "100%")));
    assert!(response.body.contains(&stat("total-checkins", "1")));
    assert!(response.body.contains(&stat("best-streak", "🔥 1")));

    let undo = client.post_htmx(&format!("/habits/{a}/checkin/undo")).await;
    assert!(undo.body.contains(&stat("week-percent", "0%")));
    assert!(undo.body.contains(&stat("total-checkins", "0")));
}

#[tokio::test]
async fn dashboard_without_habits_has_no_stats() {
    let mut client = logged_in().await;
    let dashboard = client.get("/").await;
    assert!(!dashboard.body.contains("dashboard-stats"));
}
