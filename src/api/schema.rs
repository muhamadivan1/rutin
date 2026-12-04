//! Bentuk data JSON yang diterima dan dikirim API (DTO).
//! Setara `FormRequest` (masuk) dan `JsonResource` (keluar) di Laravel.
//!
//! `#[derive(ToSchema)]` membuat skema OpenAPI langsung dari struct ini,
//! jadi dokumentasi tidak mungkin berbeda dengan kode.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::error::ApiError;
use crate::db::habits::{Habit, HabitInput};
use crate::db::users::User;
use crate::domain::habit::HabitColor;
use crate::domain::schedule::weekday_code;
use crate::routes::habit_form::{HabitForm, HabitFormErrors};
use crate::routes::view::{DashboardStats, HabitView, TodayProgress};

/// Isi request untuk membuat atau mengubah habit.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct HabitRequest {
    /// 1 sampai 80 karakter.
    #[schema(example = "Minum air 8 gelas")]
    pub name: String,
    /// Maksimal 500 karakter.
    #[serde(default)]
    pub description: Option<String>,
    /// Salah satu emoji dari daftar ikon. Bawaan: ✅
    #[serde(default)]
    #[schema(example = "💧")]
    pub icon: Option<String>,
    /// green, blue, purple, orange, rose, atau slate. Bawaan: green.
    #[serde(default)]
    #[schema(example = "blue")]
    pub color: Option<String>,
    /// Kode hari: mon, tue, wed, thu, fri, sat, sun.
    /// Tidak dikirim = setiap hari.
    #[serde(default)]
    #[schema(example = json!(["mon", "wed", "fri"]))]
    pub days: Option<Vec<String>>,
}

impl HabitRequest {
    /// Divalidasi dengan aturan yang sama persis dengan form web.
    pub fn validate(self) -> Result<HabitInput, ApiError> {
        let form = HabitForm {
            name: self.name,
            description: self.description.unwrap_or_default(),
            icon: self.icon.unwrap_or_default(),
            color: self
                .color
                .unwrap_or_else(|| HabitColor::default().as_str().to_string()),
            frequency: if self.days.is_some() {
                "custom"
            } else {
                "daily"
            }
            .to_string(),
            days: self.days.unwrap_or_default(),
        };
        form.validate().map_err(validation_error)
    }
}

fn validation_error(errors: HabitFormErrors) -> ApiError {
    let fields = [
        ("name", errors.name),
        ("description", errors.description),
        ("icon", errors.icon),
        ("color", errors.color),
        ("days", errors.schedule),
    ]
    .into_iter()
    .filter_map(|(field, message)| message.map(|m| (field.to_string(), m)))
    .collect::<BTreeMap<_, _>>();
    ApiError::Validation(fields)
}

/// Penyelesaian dalam suatu periode.
#[derive(Debug, Serialize, ToSchema)]
pub struct TallyResponse {
    /// Hari yang sudah selesai.
    pub done: u32,
    /// Hari yang seharusnya dikerjakan.
    pub due: u32,
    /// 0 sampai 100.
    pub percent: u32,
}

/// Habit beserta streak dan statistiknya.
#[derive(Debug, Serialize, ToSchema)]
pub struct HabitResponse {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub icon: String,
    pub color: String,
    /// Hari terjadwal, urut Senin sampai Minggu.
    pub days: Vec<String>,
    /// `true` jika terjadwal setiap hari.
    pub daily: bool,
    /// Jadwal dalam bahasa Indonesia, misalnya "Setiap hari".
    pub schedule_label: String,
    pub scheduled_today: bool,
    pub done_today: bool,
    pub current_streak: u32,
    pub longest_streak: u32,
    pub total_checkins: usize,
    /// Senin sampai hari ini.
    pub week: TallyResponse,
    pub created_at: DateTime<Utc>,
}

impl HabitResponse {
    pub fn build(habit: Habit, dates: &BTreeSet<NaiveDate>, today: NaiveDate) -> Self {
        let color = habit.color.as_str().to_string();
        let days = habit
            .schedule
            .weekdays()
            .into_iter()
            .map(|day| weekday_code(day).to_string())
            .collect();
        let daily = habit.schedule.is_daily();
        let created_at = habit.created_at;
        Self::from_view(
            HabitView::build(habit, dates, today),
            color,
            days,
            daily,
            created_at,
        )
    }

    fn from_view(
        view: HabitView,
        color: String,
        days: Vec<String>,
        daily: bool,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id: view.id,
            name: view.name,
            description: view.description,
            icon: view.icon,
            color,
            days,
            daily,
            schedule_label: view.schedule,
            scheduled_today: view.scheduled_today,
            done_today: view.done_today,
            current_streak: view.current_streak,
            longest_streak: view.longest_streak,
            total_checkins: view.total_checkins,
            week: TallyResponse {
                done: view.week.done,
                due: view.week.due,
                percent: view.week.percent(),
            },
            created_at,
        }
    }
}

/// Riwayat check-in satu habit.
#[derive(Debug, Serialize, ToSchema)]
pub struct CheckinsResponse {
    pub habit_id: i64,
    /// Tanggal (WIB) urut dari yang paling lama.
    pub dates: Vec<NaiveDate>,
}

/// Pemilik token.
#[derive(Debug, Serialize, ToSchema)]
pub struct MeResponse {
    pub id: i64,
    pub email: String,
    pub display_name: String,
    pub created_at: DateTime<Utc>,
}

impl From<User> for MeResponse {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            email: user.email,
            display_name: user.display_name,
            created_at: user.created_at,
        }
    }
}

/// Progres hari ini.
#[derive(Debug, Serialize, ToSchema)]
pub struct TodayResponse {
    /// Tanggal hari ini (WIB).
    pub date: NaiveDate,
    pub done: usize,
    pub total: usize,
    pub percent: usize,
}

/// Ringkasan seperti di dashboard.
#[derive(Debug, Serialize, ToSchema)]
pub struct StatsResponse {
    pub today: TodayResponse,
    /// Gabungan semua habit, Senin sampai hari ini.
    pub week: TallyResponse,
    pub total_checkins: usize,
    /// Streak berjalan terpanjang di antara semua habit.
    pub best_streak: u32,
}

impl StatsResponse {
    pub fn new(date: NaiveDate, today: TodayProgress, stats: DashboardStats) -> Self {
        Self {
            today: TodayResponse {
                date,
                done: today.done,
                total: today.total,
                percent: today.percent,
            },
            week: TallyResponse {
                done: stats.week.done,
                due: stats.week.due,
                percent: stats.week.percent(),
            },
            total_checkins: stats.total_checkins,
            best_streak: stats.best_streak,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(days: Option<Vec<&str>>) -> HabitRequest {
        HabitRequest {
            name: "Baca buku".into(),
            description: None,
            icon: None,
            color: None,
            days: days.map(|d| d.into_iter().map(String::from).collect()),
        }
    }

    #[test]
    fn omitted_days_means_daily_with_defaults() {
        let input = request(None).validate().unwrap();
        assert!(input.schedule.is_daily());
        assert_eq!(input.color, HabitColor::default());
        assert_eq!(input.icon, crate::domain::habit::DEFAULT_ICON);
    }

    #[test]
    fn listed_days_become_custom_schedule() {
        let input = request(Some(vec!["mon", "fri"])).validate().unwrap();
        assert_eq!(input.schedule.weekdays().len(), 2);
    }

    #[test]
    fn errors_are_reported_per_field() {
        let mut req = request(Some(vec![]));
        req.name = " ".into();
        req.color = Some("pink".into());
        let Err(ApiError::Validation(fields)) = req.validate() else {
            panic!("harus gagal validasi");
        };
        let keys: Vec<&str> = fields.keys().map(String::as_str).collect();
        assert_eq!(keys, ["color", "days", "name"]);
    }
}
