//! Halaman utama setelah login: habit yang terjadwal hari ini.

use askama::Template;
use axum::extract::State;
use axum::response::Html;
use tower_sessions::Session;

use super::habits::HabitView;
use super::layout::Layout;
use crate::auth::AuthUser;
use crate::db::habits;
use crate::domain::time;
use crate::error::AppResult;
use crate::state::AppState;

#[derive(Template)]
#[template(path = "dashboard.html")]
struct DashboardPage {
    layout: Layout,
    today_label: String,
    today_habits: Vec<HabitView>,
    total_habits: usize,
}

/// GET /: hanya untuk pengguna yang sudah login (lihat `AuthUser`).
pub async fn show(
    State(state): State<AppState>,
    session: Session,
    AuthUser(user): AuthUser,
) -> AppResult<Html<String>> {
    let today = time::today();
    let all = habits::list_for_user(&state.db, user.id).await?;
    let total_habits = all.len();

    let today_habits = all
        .into_iter()
        .filter(|habit| habit.schedule.is_scheduled(today))
        .map(HabitView::from)
        .collect();

    super::render(&DashboardPage {
        layout: Layout::new(&user, &session).await?,
        today_label: time::format_date_long(today),
        today_habits,
        total_habits,
    })
}
