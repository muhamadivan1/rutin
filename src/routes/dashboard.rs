//! Halaman utama setelah login: habit yang terjadwal hari ini.

use askama::Template;
use axum::extract::State;
use axum::response::Html;
use tower_sessions::Session;

use super::layout::Layout;
use super::view::{DashboardStats, HabitView, TodayProgress, load_habit_views};
use crate::auth::AuthUser;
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
    progress: TodayProgress,
    stats: DashboardStats,
    /// Dipakai partial `today_progress.html`; `false` di halaman penuh.
    oob: bool,
}

/// GET /: hanya untuk pengguna yang sudah login (lihat `AuthUser`).
pub async fn show(
    State(state): State<AppState>,
    session: Session,
    AuthUser(user): AuthUser,
) -> AppResult<Html<String>> {
    let today = time::today();
    let views = load_habit_views(&state.db, user.id, today).await?;
    let total_habits = views.len();
    let progress = TodayProgress::from_views(&views);
    let stats = DashboardStats::from_views(&views);
    let today_habits = views.into_iter().filter(|v| v.scheduled_today).collect();

    super::render(&DashboardPage {
        layout: Layout::new(&user, &session).await?,
        today_label: time::format_date_long(today),
        today_habits,
        total_habits,
        progress,
        stats,
        oob: false,
    })
}
