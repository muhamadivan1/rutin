//! Data siap tampil untuk template: habit beserta streak dan status hari ini.
//! Mirip API Resource / View Model di Laravel: memisahkan "bentuk data di
//! database" dari "bentuk data yang dibutuhkan halaman".

use std::collections::BTreeSet;

use chrono::NaiveDate;
use sqlx::SqlitePool;

use crate::db::checkins;
use crate::db::habits::{self, Habit};
use crate::domain::heatmap::{CellState, Heatmap};
use crate::domain::stats::{self, Tally};
use crate::domain::{streak, time};

/// Satu habit untuk ditampilkan di daftar, dashboard, dan halaman detail.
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
    /// Jumlah seluruh check-in habit ini.
    pub total_checkins: usize,
    /// Penyelesaian minggu ini (Senin sampai hari ini).
    pub week: Tally,
}

impl HabitView {
    pub fn build(habit: Habit, dates: &BTreeSet<NaiveDate>, today: NaiveDate) -> Self {
        let streaks = streak::compute(habit.schedule, dates, today);
        let start = stats::tracking_start(time::local_date(habit.created_at), dates);
        Self {
            id: habit.id,
            icon_bg: habit.color.soft_class(),
            solid: habit.color.solid_class(),
            schedule: habit.schedule.label(),
            scheduled_today: habit.schedule.is_scheduled(today),
            done_today: dates.contains(&today),
            current_streak: streaks.current,
            longest_streak: streaks.longest,
            total_checkins: dates.len(),
            week: stats::week_completion(habit.schedule, dates, start, today),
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

/// Ringkasan di dashboard, gabungan dari semua habit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DashboardStats {
    pub week: Tally,
    pub total_checkins: usize,
    /// Streak berjalan terpanjang di antara semua habit.
    pub best_streak: u32,
}

impl DashboardStats {
    pub fn from_views(views: &[HabitView]) -> Self {
        let mut week = Tally::default();
        for view in views {
            week += view.week;
        }
        Self {
            week,
            total_checkins: views.iter().map(|v| v.total_checkins).sum(),
            best_streak: views.iter().map(|v| v.current_streak).max().unwrap_or(0),
        }
    }
}

// ======================= Heatmap =======================

pub struct HeatmapView {
    pub weeks: Vec<HeatmapWeek>,
    /// Hari selesai dari hari yang seharusnya, dalam 365 hari terakhir.
    pub tally: Tally,
}

pub struct HeatmapWeek {
    pub month_label: Option<&'static str>,
    pub cells: Vec<HeatmapCell>,
}

pub struct HeatmapCell {
    pub date: NaiveDate,
    /// Kode status untuk atribut `data-state` (dipakai test dan CSS).
    pub state: &'static str,
    /// Kelas Tailwind warna kotak.
    pub class: &'static str,
    /// Teks tooltip; kosong untuk kotak di luar rentang.
    pub title: String,
}

impl HeatmapView {
    /// `solid`: kelas warna habit untuk hari yang selesai.
    pub fn build(heatmap: Heatmap, solid: &'static str) -> Self {
        let weeks = heatmap
            .weeks
            .into_iter()
            .map(|week| HeatmapWeek {
                month_label: week.month_label,
                cells: week
                    .days
                    .into_iter()
                    .map(|cell| HeatmapCell::new(cell.date, cell.state, solid))
                    .collect(),
            })
            .collect();
        Self {
            weeks,
            tally: Tally {
                done: heatmap.done,
                due: heatmap.due,
            },
        }
    }
}

impl HeatmapCell {
    fn new(date: NaiveDate, state: CellState, solid: &'static str) -> Self {
        // (kode, kelas warna, label tooltip)
        let (code, class, label) = match state {
            CellState::Done => ("done", solid, Some("Selesai")),
            CellState::Missed => ("missed", "bg-slate-200 dark:bg-slate-700", Some("Terlewat")),
            CellState::Pending => (
                "pending",
                "bg-white ring-1 ring-inset ring-slate-400 dark:bg-slate-900 dark:ring-slate-500",
                Some("Belum check-in"),
            ),
            CellState::Unscheduled => (
                "unscheduled",
                "bg-slate-50 dark:bg-slate-800/40",
                Some("Tidak terjadwal"),
            ),
            CellState::Untracked => ("untracked", "bg-transparent", Some("Belum dilacak")),
            CellState::Future => ("future", "bg-transparent", None),
            CellState::Outside => ("outside", "bg-transparent", None),
        };
        let title = label
            .map(|label| format!("{}: {label}", time::format_date_long(date)))
            .unwrap_or_default();
        Self {
            date,
            state: code,
            class,
            title,
        }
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

    #[test]
    fn heatmap_cell_has_indonesian_tooltip() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
        let cell = HeatmapCell::new(date, CellState::Done, "bg-emerald-500");
        assert_eq!(cell.state, "done");
        assert_eq!(cell.class, "bg-emerald-500");
        assert_eq!(cell.title, "Kamis, 3 Desember 2026: Selesai");

        let future = HeatmapCell::new(date, CellState::Future, "bg-emerald-500");
        assert_eq!(future.title, "");
    }
}
