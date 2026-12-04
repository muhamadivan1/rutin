//! Endpoint REST API v1. Setara `routes/api.php` + controller API di Laravel.
//!
//! Atribut `#[utoipa::path]` di atas tiap handler adalah dokumentasi OpenAPI
//! endpoint itu. Dokumen lengkapnya disusun di `api/mod.rs`.

use axum::Json;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;

use super::error::{ApiError, ApiResult, ErrorBody};
use super::extract::{ApiJson, ApiPath, ApiUser};
use super::schema::{CheckinsResponse, HabitRequest, HabitResponse, MeResponse, StatsResponse};
use crate::db::checkins;
use crate::db::habits::{self, Habit};
use crate::domain::time;
use crate::routes::view::{DashboardStats, TodayProgress, load_habit_views};
use crate::state::AppState;

/// Mengambil habit milik pengguna, atau 404.
async fn find_habit(state: &AppState, user_id: i64, id: i64) -> ApiResult<Habit> {
    habits::find_for_user(&state.db, user_id, id)
        .await?
        .ok_or(ApiError::NotFound)
}

/// Habit beserta statistiknya (butuh riwayat check-in).
async fn habit_response(state: &AppState, habit: Habit) -> ApiResult<HabitResponse> {
    let dates = checkins::dates_for_habit(&state.db, habit.id).await?;
    Ok(HabitResponse::build(habit, &dates, time::today()))
}

/// Data pemilik token.
#[utoipa::path(
    get, path = "/api/v1/me", tag = "akun",
    responses(
        (status = 200, body = MeResponse),
        (status = 401, body = ErrorBody, description = "Token tidak valid"),
    )
)]
pub async fn me(ApiUser(user): ApiUser) -> Json<MeResponse> {
    Json(user.into())
}

/// Semua habit, terbaru di atas.
#[utoipa::path(
    get, path = "/api/v1/habits", tag = "habit",
    responses(
        (status = 200, body = [HabitResponse]),
        (status = 401, body = ErrorBody),
    )
)]
pub async fn list_habits(
    State(state): State<AppState>,
    ApiUser(user): ApiUser,
) -> ApiResult<Json<Vec<HabitResponse>>> {
    let today = time::today();
    let list = habits::list_for_user(&state.db, user.id).await?;
    let mut dates = checkins::dates_for_user(&state.db, user.id).await?;
    let body = list
        .into_iter()
        .map(|habit| {
            let habit_dates = dates.remove(&habit.id).unwrap_or_default();
            HabitResponse::build(habit, &habit_dates, today)
        })
        .collect();
    Ok(Json(body))
}

/// Membuat habit.
#[utoipa::path(
    post, path = "/api/v1/habits", tag = "habit",
    request_body = HabitRequest,
    responses(
        (status = 201, body = HabitResponse,
            headers(("Location" = String, description = "URL habit baru"))),
        (status = 401, body = ErrorBody),
        (status = 422, body = ErrorBody, description = "Validasi gagal"),
    )
)]
pub async fn create_habit(
    State(state): State<AppState>,
    ApiUser(user): ApiUser,
    ApiJson(request): ApiJson<HabitRequest>,
) -> ApiResult<impl IntoResponse> {
    let input = request.validate()?;
    let habit = habits::create(&state.db, user.id, &input).await?;
    let location = format!("/api/v1/habits/{}", habit.id);
    let body = habit_response(&state, habit).await?;
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(body),
    ))
}

/// Satu habit.
#[utoipa::path(
    get, path = "/api/v1/habits/{id}", tag = "habit",
    params(("id" = i64, Path, description = "Id habit")),
    responses(
        (status = 200, body = HabitResponse),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub async fn get_habit(
    State(state): State<AppState>,
    ApiUser(user): ApiUser,
    ApiPath(id): ApiPath<i64>,
) -> ApiResult<Json<HabitResponse>> {
    let habit = find_habit(&state, user.id, id).await?;
    Ok(Json(habit_response(&state, habit).await?))
}

/// Mengganti seluruh isi habit (field yang tidak dikirim kembali ke bawaan).
#[utoipa::path(
    put, path = "/api/v1/habits/{id}", tag = "habit",
    params(("id" = i64, Path, description = "Id habit")),
    request_body = HabitRequest,
    responses(
        (status = 200, body = HabitResponse),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 422, body = ErrorBody),
    )
)]
pub async fn update_habit(
    State(state): State<AppState>,
    ApiUser(user): ApiUser,
    ApiPath(id): ApiPath<i64>,
    ApiJson(request): ApiJson<HabitRequest>,
) -> ApiResult<Json<HabitResponse>> {
    // Cek kepemilikan dulu: habit orang lain harus 404, bukan 422.
    find_habit(&state, user.id, id).await?;
    let input = request.validate()?;
    let habit = habits::update(&state.db, user.id, id, &input)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(Json(habit_response(&state, habit).await?))
}

/// Menghapus habit beserta riwayat check-in-nya.
#[utoipa::path(
    delete, path = "/api/v1/habits/{id}", tag = "habit",
    params(("id" = i64, Path, description = "Id habit")),
    responses(
        (status = 204, description = "Terhapus"),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub async fn delete_habit(
    State(state): State<AppState>,
    ApiUser(user): ApiUser,
    ApiPath(id): ApiPath<i64>,
) -> ApiResult<StatusCode> {
    if !habits::delete(&state.db, user.id, id).await? {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Semua tanggal check-in sebuah habit.
#[utoipa::path(
    get, path = "/api/v1/habits/{id}/checkins", tag = "check-in",
    params(("id" = i64, Path, description = "Id habit")),
    responses(
        (status = 200, body = CheckinsResponse),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub async fn list_checkins(
    State(state): State<AppState>,
    ApiUser(user): ApiUser,
    ApiPath(id): ApiPath<i64>,
) -> ApiResult<Json<CheckinsResponse>> {
    let habit = find_habit(&state, user.id, id).await?;
    let dates = checkins::dates_for_habit(&state.db, habit.id).await?;
    Ok(Json(CheckinsResponse {
        habit_id: habit.id,
        dates: dates.into_iter().collect(),
    }))
}

/// Menandai selesai hari ini. Idempoten: memanggil dua kali tetap satu check-in.
#[utoipa::path(
    put, path = "/api/v1/habits/{id}/checkins/today", tag = "check-in",
    params(("id" = i64, Path, description = "Id habit")),
    responses(
        (status = 200, body = HabitResponse, description = "Habit setelah check-in"),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 422, body = ErrorBody, description = "Habit tidak terjadwal hari ini"),
    )
)]
pub async fn check_in_today(
    State(state): State<AppState>,
    ApiUser(user): ApiUser,
    ApiPath(id): ApiPath<i64>,
) -> ApiResult<Json<HabitResponse>> {
    set_today(&state, user.id, id, true).await
}

/// Membatalkan check-in hari ini. Idempoten.
#[utoipa::path(
    delete, path = "/api/v1/habits/{id}/checkins/today", tag = "check-in",
    params(("id" = i64, Path, description = "Id habit")),
    responses(
        (status = 200, body = HabitResponse, description = "Habit setelah dibatalkan"),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 422, body = ErrorBody, description = "Habit tidak terjadwal hari ini"),
    )
)]
pub async fn undo_today(
    State(state): State<AppState>,
    ApiUser(user): ApiUser,
    ApiPath(id): ApiPath<i64>,
) -> ApiResult<Json<HabitResponse>> {
    set_today(&state, user.id, id, false).await
}

async fn set_today(
    state: &AppState,
    user_id: i64,
    id: i64,
    done: bool,
) -> ApiResult<Json<HabitResponse>> {
    let today = time::today();
    let habit = find_habit(state, user_id, id).await?;
    if !habit.schedule.is_scheduled(today) {
        return Err(ApiError::Unprocessable(
            "Habit ini tidak terjadwal hari ini.".into(),
        ));
    }
    if done {
        checkins::insert(&state.db, habit.id, today).await?;
    } else {
        checkins::delete(&state.db, habit.id, today).await?;
    }
    Ok(Json(habit_response(state, habit).await?))
}

/// Ringkasan seperti di dashboard.
#[utoipa::path(
    get, path = "/api/v1/stats", tag = "akun",
    responses(
        (status = 200, body = StatsResponse),
        (status = 401, body = ErrorBody),
    )
)]
pub async fn stats(
    State(state): State<AppState>,
    ApiUser(user): ApiUser,
) -> ApiResult<Json<StatsResponse>> {
    let today = time::today();
    let views = load_habit_views(&state.db, user.id, today).await?;
    Ok(Json(StatsResponse::new(
        today,
        TodayProgress::from_views(&views),
        DashboardStats::from_views(&views),
    )))
}
