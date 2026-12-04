//! Data siap tampil untuk template: habit beserta streak dan status hari ini.
//! Mirip API Resource / View Model di Laravel: memisahkan "bentuk data di
//! database" dari "bentuk data yang dibutuhkan halaman".

use std::collections::BTreeSet;

use chrono::NaiveDate;
use sqlx::SqlitePool;

use crate::db::checkins;
use crate::db::habits::{self, Habit};
use crate::domain::streak;

/// Satu habit untuk ditampilkan di daftar dan di dashboard.
pub struct HabitView {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub icon: String,
    /// Kelas Tailwind latar ikon.
    pub icon_bg: &'static str,
    /// Kelas Tailwind warna solid (tombol yang sudah dicentang).
    pub solid: &'static str,
    pub schedule: String,
    pub scheduled_today: bool,
    pub done_today: bool,
    pub current_streak: u32,
    pub longest_streak: u32,
}

impl HabitView {
    pub fn build(habit: Habit, dates: &BTreeSet<NaiveDate>, today: NaiveDate) -> Self {
        let streaks = streak::compute(habit.schedule, dates, today);
        Self {
            id: habit.id,
            icon_bg: habit.color.soft_class(),
            solid: habit.color.solid_class(),
            schedule: habit.schedule.label(),
            scheduled_today: habit.schedule.is_scheduled(today),
            done_today: dates.contains(&today),
            current_streak: streaks.current,
            longest_streak: streaks.longest,
            name: habit.name,
            description: habit.description,
            icon: habit.icon,
        }
    }
}

/// Semua habit milik pengguna beserta streak-nya (2 query, berapa pun jumlah habit).
pub async fn load_habit_views(
    pool: &SqlitePool,
    user_id: i64,
    today: NaiveDate,
) -> sqlx::Result<Vec<HabitView>> {
    let habits = habits::list_for_user(pool, user_id).await?;
    let mut dates = checkins::dates_for_user(pool, user_id).await?;
    let empty = BTreeSet::new();

    Ok(habits
        .into_iter()
        .map(|habit| {
            // `remove` memindahkan set keluar dari map tanpa menyalinnya.
            let habit_dates = dates.remove(&habit.id);
            HabitView::build(habit, habit_dates.as_ref().unwrap_or(&empty), today)
        })
        .collect())
}

/// Progres hari ini: berapa habit terjadwal yang sudah selesai.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TodayProgress {
    pub done: usize,
    pub total: usize,
    /// 0 sampai 100, dibulatkan ke bawah.
    pub percent: usize,
}

impl TodayProgress {
    pub fn new(done: usize, total: usize) -> Self {
        // checked_div menghasilkan None jika total = 0 (pembagian dengan nol).
        let percent = (done * 100).checked_div(total).unwrap_or(0);
        Self {
            done,
            total,
            percent,
        }
    }

    pub fn from_views(views: &[HabitView]) -> Self {
        let today: Vec<&HabitView> = views.iter().filter(|v| v.scheduled_today).collect();
        let done = today.iter().filter(|v| v.done_today).count();
        Self::new(done, today.len())
    }

    pub fn all_done(&self) -> bool {
        self.total > 0 && self.done == self.total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_is_rounded_down() {
        assert_eq!(TodayProgress::new(1, 3).percent, 33);
        assert_eq!(TodayProgress::new(2, 3).percent, 66);
        assert_eq!(TodayProgress::new(3, 3).percent, 100);
    }

    #[test]
    fn no_habits_today_is_zero_percent_and_not_all_done() {
        let progress = TodayProgress::new(0, 0);
        assert_eq!(progress.percent, 0);
        assert!(!progress.all_done());
    }

    #[test]
    fn all_done_only_when_every_habit_is_done() {
        assert!(TodayProgress::new(2, 2).all_done());
        assert!(!TodayProgress::new(1, 2).all_done());
    }
}
