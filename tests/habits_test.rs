//! Integration test CRUD habit lewat HTTP.

mod common;

use axum::http::StatusCode;
use chrono::Datelike;
use common::{TestClient, TestResponse};
use rutin::db::habits;
use rutin::domain::schedule::weekday_code;
use rutin::domain::time;

const PASSWORD: &str = "rahasia123";

fn assert_redirect(response: &TestResponse, to: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{response:?}");
    assert_eq!(response.location.as_deref(), Some(to));
}

async fn logged_in(email: &str) -> TestClient {
    let mut client = TestClient::new().await;
    client.register(email, PASSWORD).await;
    client
}

async fn create_daily(client: &mut TestClient, name: &str) -> TestResponse {
    client
        .post_form(
            "/habits",
            &[
                ("name", name),
                ("description", ""),
                ("icon", "🏃"),
                ("color", "blue"),
                ("frequency", "daily"),
            ],
        )
        .await
}

async fn first_habit_id(client: &TestClient) -> i64 {
    sqlx::query_scalar("SELECT id FROM habits ORDER BY id LIMIT 1")
        .fetch_one(&client.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn guest_cannot_open_habit_pages() {
    let mut client = TestClient::new().await;
    assert_redirect(&client.get("/habits").await, "/login");
    assert_redirect(&client.get("/habits/new").await, "/login");
    assert_redirect(&create_daily(&mut client, "Olahraga").await, "/login");
}

#[tokio::test]
async fn empty_list_shows_call_to_action() {
    let mut client = logged_in("ivan@example.com").await;
    let page = client.get("/habits").await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("Belum ada habit"));
}

#[tokio::test]
async fn create_daily_habit_and_see_flash_once() {
    let mut client = logged_in("ivan@example.com").await;

    assert_redirect(&create_daily(&mut client, "Olahraga").await, "/habits");

    let list = client.get("/habits").await;
    assert!(list.body.contains("Olahraga"));
    assert!(list.body.contains("Setiap hari"));
    assert!(list.body.contains("berhasil dibuat"));

    // Flash message hanya tampil sekali.
    let again = client.get("/habits").await;
    assert!(!again.body.contains("berhasil dibuat"));
}

#[tokio::test]
async fn create_habit_on_specific_days() {
    let mut client = logged_in("ivan@example.com").await;

    let response = client
        .post_form(
            "/habits",
            &[
                ("name", "Gym"),
                ("icon", "💪"),
                ("color", "red"),
                ("frequency", "custom"),
                ("days", "mon"),
                ("days", "wed"),
                ("days", "fri"),
            ],
        )
        .await;
    assert_redirect(&response, "/habits");

    let list = client.get("/habits").await;
    assert!(list.body.contains("Sen, Rab, Jum"));
}

#[tokio::test]
async fn invalid_habit_shows_errors_and_keeps_input() {
    let mut client = logged_in("ivan@example.com").await;

    let response = client
        .post_form(
            "/habits",
            &[
                ("name", ""),
                ("description", "tetap ada"),
                ("icon", "🏃"),
                ("color", "pink"),
                ("frequency", "custom"),
            ],
        )
        .await;

    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(response.body.contains("Nama habit wajib diisi."));
    assert!(response.body.contains("Pilih warna dari daftar."));
    assert!(response.body.contains("Pilih minimal satu hari."));
    assert!(response.body.contains("tetap ada"));

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM habits")
        .fetch_one(&client.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn edit_page_is_prefilled() {
    let mut client = logged_in("ivan@example.com").await;
    create_daily(&mut client, "Olahraga").await;
    let id = first_habit_id(&client).await;

    let page = client.get(&format!("/habits/{id}/edit")).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("Ubah habit"));
    assert!(page.body.contains("value=\"Olahraga\""));
}

#[tokio::test]
async fn update_habit() {
    let mut client = logged_in("ivan@example.com").await;
    create_daily(&mut client, "Olahraga").await;
    let id = first_habit_id(&client).await;

    let response = client
        .post_form(
            &format!("/habits/{id}"),
            &[
                ("name", "Lari pagi"),
                ("icon", "🏃"),
                ("color", "green"),
                ("frequency", "custom"),
                ("days", "sat"),
                ("days", "sun"),
            ],
        )
        .await;
    assert_redirect(&response, "/habits");

    let list = client.get("/habits").await;
    assert!(list.body.contains("Lari pagi"));
    assert!(list.body.contains("Akhir pekan"));
    assert!(!list.body.contains("Olahraga"));
}

#[tokio::test]
async fn delete_habit() {
    let mut client = logged_in("ivan@example.com").await;
    create_daily(&mut client, "Olahraga").await;
    let id = first_habit_id(&client).await;

    assert_redirect(
        &client.post_form(&format!("/habits/{id}/delete"), &[]).await,
        "/habits",
    );
    let list = client.get("/habits").await;
    assert!(list.body.contains("Belum ada habit"));
    assert!(list.body.contains("berhasil dihapus"));
}

#[tokio::test]
async fn other_users_habits_return_404() {
    let mut ivan = logged_in("ivan@example.com").await;
    create_daily(&mut ivan, "Rahasia Ivan").await;
    let id = first_habit_id(&ivan).await;

    // Budi login di database yang sama.
    let mut budi = ivan.fork_without_cookies();
    budi.register("budi@example.com", PASSWORD).await;

    assert_eq!(
        budi.get(&format!("/habits/{id}/edit")).await.status,
        StatusCode::NOT_FOUND
    );
    let update = budi
        .post_form(
            &format!("/habits/{id}"),
            &[
                ("name", "Dibajak"),
                ("icon", "✅"),
                ("color", "green"),
                ("frequency", "daily"),
            ],
        )
        .await;
    assert_eq!(update.status, StatusCode::NOT_FOUND);
    assert_eq!(
        budi.post_form(&format!("/habits/{id}/delete"), &[])
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert!(!budi.get("/habits").await.body.contains("Rahasia Ivan"));

    // Habit Ivan tetap utuh.
    let habit = habits::find_for_user(&ivan.pool, 1, id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(habit.name, "Rahasia Ivan");
}

#[tokio::test]
async fn dashboard_only_lists_habits_scheduled_today() {
    let mut client = logged_in("ivan@example.com").await;
    let today = time::today().weekday();
    let tomorrow = today.succ();

    for (name, day) in [("Habit Hari Ini", today), ("Habit Besok", tomorrow)] {
        client
            .post_form(
                "/habits",
                &[
                    ("name", name),
                    ("icon", "✅"),
                    ("color", "green"),
                    ("frequency", "custom"),
                    ("days", weekday_code(day)),
                ],
            )
            .await;
    }
    // Buang flash "Habit Besok berhasil dibuat" supaya tidak ikut terbaca.
    client.get("/habits").await;

    let dashboard = client.get("/").await;
    assert!(dashboard.body.contains("Habit Hari Ini"));
    assert!(!dashboard.body.contains("Habit Besok"));
    assert!(
        dashboard
            .body
            .contains(&time::format_date_long(time::today()))
    );
}

#[tokio::test]
async fn dashboard_shows_rest_day_message() {
    let mut client = logged_in("ivan@example.com").await;
    let not_today = time::today().weekday().succ();
    client
        .post_form(
            "/habits",
            &[
                ("name", "Bukan hari ini"),
                ("icon", "✅"),
                ("color", "green"),
                ("frequency", "custom"),
                ("days", weekday_code(not_today)),
            ],
        )
        .await;

    let dashboard = client.get("/").await;
    assert!(
        dashboard
            .body
            .contains("Tidak ada habit terjadwal hari ini")
    );
}
