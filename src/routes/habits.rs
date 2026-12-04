//! CRUD habit. Setara `HabitController` resource di Laravel:
//!
//! | Method | URL                  | Handler  | Laravel   |
//! |--------|----------------------|----------|-----------|
//! | GET    | /habits              | `index`  | index     |
//! | GET    | /habits/new          | `new`    | create    |
//! | POST   | /habits              | `create` | store     |
//! | GET    | /habits/{id}         | `show`   | show      |
//! | GET    | /habits/{id}/edit    | `edit`   | edit      |
//! | POST   | /habits/{id}         | `update` | update    |
//! | POST   | /habits/{id}/delete  | `delete` | destroy   |
//!
//! Form HTML hanya mendukung GET dan POST. Laravel menyiasatinya dengan
//! `@method('PUT')`; di sini cukup memakai URL yang berbeda.

use askama::Template;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum_extra::extract::Form;
use tower_sessions::Session;

use super::habit_form::{FormOptions, HabitForm, HabitFormErrors};
use super::layout::{Layout, flash};
use super::view::{HabitView, HeatmapView, load_habit_views};
use crate::auth::AuthUser;
use crate::db::{checkins, habits};
use crate::domain::{heatmap, stats, time};
use crate::error::{AppError, AppResult};
use crate::state::AppState;

// ======================= Daftar =======================

#[derive(Template)]
#[template(path = "habits/index.html")]
struct IndexPage {
    layout: Layout,
    habits: Vec<HabitView>,
}

/// GET /habits
pub async fn index(
    State(state): State<AppState>,
    session: Session,
    AuthUser(user): AuthUser,
) -> AppResult<Html<String>> {
    let habits = load_habit_views(&state.db, user.id, time::today()).await?;
    super::render(&IndexPage {
        layout: Layout::new(&user, &session).await?,
        habits,
    })
}

// ======================= Detail =======================

#[derive(Template)]
#[template(path = "habits/show.html")]
struct ShowPage {
    layout: Layout,
    habit: HabitView,
    heatmap: HeatmapView,
}

/// GET /habits/{id}: statistik dan heatmap 365 hari.
pub async fn show(
    State(state): State<AppState>,
    session: Session,
    AuthUser(user): AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Html<String>> {
    let habit = habits::find_for_user(&state.db, user.id, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let dates = checkins::dates_for_habit(&state.db, habit.id).await?;
    let today = time::today();

    let start = stats::tracking_start(time::local_date(habit.created_at), &dates);
    let heatmap = heatmap::build(habit.schedule, &dates, start, today);
    let heatmap = HeatmapView::build(heatmap, habit.color.solid_class());

    super::render(&ShowPage {
        layout: Layout::new(&user, &session).await?,
        habit: HabitView::build(habit, &dates, today),
        heatmap,
    })
}

// ======================= Form (tambah & ubah) =======================

#[derive(Template)]
#[template(path = "habits/form.html")]
struct FormPage {
    layout: Layout,
    heading: &'static str,
    action: String,
    submit_label: &'static str,
    form: HabitForm,
    errors: HabitFormErrors,
    options: FormOptions,
}

impl FormPage {
    fn new_habit(layout: Layout, form: HabitForm, errors: HabitFormErrors) -> Self {
        Self {
            layout,
            heading: "Habit baru",
            action: "/habits".to_string(),
            submit_label: "Simpan habit",
            options: FormOptions::for_form(&form),
            form,
            errors,
        }
    }

    fn edit_habit(layout: Layout, id: i64, form: HabitForm, errors: HabitFormErrors) -> Self {
        Self {
            layout,
            heading: "Ubah habit",
            action: format!("/habits/{id}"),
            submit_label: "Simpan perubahan",
            options: FormOptions::for_form(&form),
            form,
            errors,
        }
    }
}

/// GET /habits/new
pub async fn new(session: Session, AuthUser(user): AuthUser) -> AppResult<Html<String>> {
    let layout = Layout::new(&user, &session).await?;
    super::render(&FormPage::new_habit(
        layout,
        HabitForm::blank(),
        HabitFormErrors::default(),
    ))
}

/// POST /habits
pub async fn create(
    State(state): State<AppState>,
    session: Session,
    AuthUser(user): AuthUser,
    Form(form): Form<HabitForm>,
) -> AppResult<Response> {
    match form.validate() {
        Ok(input) => {
            let habit = habits::create(&state.db, user.id, &input).await?;
            flash(
                &session,
                format!("Habit \"{}\" berhasil dibuat.", habit.name),
            )
            .await?;
            Ok(Redirect::to("/habits").into_response())
        }
        Err(errors) => {
            let layout = Layout::new(&user, &session).await?;
            let page = FormPage::new_habit(layout, form, errors);
            Ok((StatusCode::UNPROCESSABLE_ENTITY, super::render(&page)?).into_response())
        }
    }
}

/// GET /habits/{id}/edit
pub async fn edit(
    State(state): State<AppState>,
    session: Session,
    AuthUser(user): AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Html<String>> {
    let habit = habits::find_for_user(&state.db, user.id, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let layout = Layout::new(&user, &session).await?;
    super::render(&FormPage::edit_habit(
        layout,
        habit.id,
        HabitForm::from_habit(&habit),
        HabitFormErrors::default(),
    ))
}

/// POST /habits/{id}
pub async fn update(
    State(state): State<AppState>,
    session: Session,
    AuthUser(user): AuthUser,
    Path(id): Path<i64>,
    Form(form): Form<HabitForm>,
) -> AppResult<Response> {
    match form.validate() {
        Ok(input) => {
            let habit = habits::update(&state.db, user.id, id, &input)
                .await?
                .ok_or(AppError::NotFound)?;
            flash(
                &session,
                format!("Habit \"{}\" berhasil diubah.", habit.name),
            )
            .await?;
            Ok(Redirect::to("/habits").into_response())
        }
        Err(errors) => {
            // Pastikan habit memang milik pengguna sebelum menampilkan form-nya.
            habits::find_for_user(&state.db, user.id, id)
                .await?
                .ok_or(AppError::NotFound)?;
            let layout = Layout::new(&user, &session).await?;
            let page = FormPage::edit_habit(layout, id, form, errors);
            Ok((StatusCode::UNPROCESSABLE_ENTITY, super::render(&page)?).into_response())
        }
    }
}

// ======================= Hapus =======================

/// POST /habits/{id}/delete
pub async fn delete(
    State(state): State<AppState>,
    session: Session,
    AuthUser(user): AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Redirect> {
    if !habits::delete(&state.db, user.id, id).await? {
        return Err(AppError::NotFound);
    }
    flash(&session, "Habit berhasil dihapus.").await?;
    Ok(Redirect::to("/habits"))
}
