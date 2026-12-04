//! Check-in harian dan pembatalannya.
//!
//! | Method | URL                        | Fungsi                 |
//! |--------|----------------------------|------------------------|
//! | POST   | /habits/{id}/checkin       | tandai selesai hari ini |
//! | POST   | /habits/{id}/checkin/undo  | batalkan check-in       |
//!
//! Tombolnya adalah `<form>` biasa yang juga diberi atribut `hx-post`:
//! - Dengan JavaScript (HTMX): request dikirim di latar belakang dan server
//!   membalas **potongan HTML** satu baris habit + bar progres. Halaman
//!   tidak reload.
//! - Tanpa JavaScript: form terkirim biasa, server membalas redirect ke
//!   dashboard. Fitur tetap jalan (*progressive enhancement*).

use askama::Template;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Redirect, Response};

use super::view::{DashboardStats, HabitView, TodayProgress, load_habit_views};
use crate::auth::{AuthUser, is_htmx};
use crate::db::{checkins, habits};
use crate::domain::time;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// Balasan untuk HTMX: baris habit yang diperbarui, ditambah bar progres
/// dan ringkasan statistik yang ditukar lewat `hx-swap-oob` (out-of-band, di luar target utama).
#[derive(Template)]
#[template(path = "partials/checkin_response.html")]
struct CheckinResponse {
    row: HabitView,
    progress: TodayProgress,
    stats: DashboardStats,
    oob: bool,
}

/// POST /habits/{id}/checkin
pub async fn check_in(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> AppResult<Response> {
    set_done(&state, user.id, id, is_htmx(&headers), true).await
}

/// POST /habits/{id}/checkin/undo
pub async fn undo(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> AppResult<Response> {
    set_done(&state, user.id, id, is_htmx(&headers), false).await
}

/// Logika bersama check-in dan pembatalan.
/// Keduanya *idempoten*: mengirim dua kali hasilnya sama dengan sekali.
async fn set_done(
    state: &AppState,
    user_id: i64,
    habit_id: i64,
    htmx: bool,
    done: bool,
) -> AppResult<Response> {
    let today = time::today();

    let habit = habits::find_for_user(&state.db, user_id, habit_id)
        .await?
        .ok_or(AppError::NotFound)?;

    if !habit.schedule.is_scheduled(today) {
        return Err(AppError::Unprocessable(
            "Habit ini tidak terjadwal hari ini.".into(),
        ));
    }

    if done {
        checkins::insert(&state.db, habit.id, today).await?;
    } else {
        checkins::delete(&state.db, habit.id, today).await?;
    }

    if !htmx {
        return Ok(Redirect::to("/").into_response());
    }

    let views = load_habit_views(&state.db, user_id, today).await?;
    let progress = TodayProgress::from_views(&views);
    let stats = DashboardStats::from_views(&views);
    let row = views
        .into_iter()
        .find(|view| view.id == habit_id)
        .ok_or(AppError::NotFound)?;

    Ok(super::render(&CheckinResponse {
        row,
        progress,
        stats,
        oob: true,
    })?
    .into_response())
}
