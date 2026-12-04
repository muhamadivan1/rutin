//! Heatmap riwayat ala grafik kontribusi GitHub: 365 hari terakhir,
//! disusun per minggu (kolom) dan per hari Senin–Minggu (baris).
//!
//! ```text
//!        minggu 1  minggu 2  ...  minggu 53
//! Sen      ■         ■              ■
//! Sel      □         ■              ·  <- masa depan
//! ...
//! Min      ■         □              ·
//! ```
//!
//! Modul ini hanya menentukan *status* setiap tanggal. Warna dan teks
//! tooltip ditentukan oleh lapisan tampilan (`routes::view`).

use std::collections::BTreeSet;

use chrono::{Datelike, Days, NaiveDate};

use super::schedule::Schedule;

/// Jumlah hari yang ditampilkan, termasuk hari ini.
pub const DAYS_SHOWN: u64 = 365;

/// Status satu tanggal di heatmap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellState {
    /// Sudah check-in.
    Done,
    /// Hari terjadwal yang sudah lewat tanpa check-in.
    Missed,
    /// Hari ini terjadwal, tapi belum check-in (belum terlambat).
    Pending,
    /// Bukan hari terjadwal.
    Unscheduled,
    /// Sebelum habit mulai dilacak.
    Untracked,
    /// Setelah hari ini (sisa kolom minggu terakhir).
    Future,
    /// Sebelum rentang 365 hari (sisa kolom minggu pertama).
    Outside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub date: NaiveDate,
    pub state: CellState,
}

/// Satu kolom heatmap: 7 hari, Senin sampai Minggu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Week {
    pub days: Vec<Cell>,
    /// Nama bulan singkat jika minggu ini memuat tanggal 1.
    pub month_label: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heatmap {
    pub weeks: Vec<Week>,
    /// Jumlah hari selesai dalam rentang.
    pub done: u32,
    /// Jumlah hari terjadwal yang sudah lewat (ditambah hari ini jika sudah selesai).
    /// Hari ini yang belum check-in tidak dihitung, supaya tingkat
    /// keberhasilan tidak turun hanya karena hari belum berakhir.
    pub due: u32,
}

const MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

/// Menyusun heatmap.
///
/// `tracking_start`: tanggal habit mulai dilacak. Hari sebelumnya tidak
/// dianggap "terlewat" (lihat `stats::tracking_start`).
pub fn build(
    schedule: Schedule,
    dates: &BTreeSet<NaiveDate>,
    tracking_start: NaiveDate,
    today: NaiveDate,
) -> Heatmap {
    let range_start = today - Days::new(DAYS_SHOWN - 1);
    let grid_start =
        range_start - Days::new(u64::from(range_start.weekday().num_days_from_monday()));

    let mut weeks = Vec::new();
    let mut done = 0;
    let mut due = 0;
    let mut week_start = grid_start;

    while week_start <= today {
        let days: Vec<Cell> = week_start
            .iter_days()
            .take(7)
            .map(|date| {
                let state = state_of(date, schedule, dates, tracking_start, range_start, today);
                match state {
                    CellState::Done => {
                        done += 1;
                        due += 1;
                    }
                    CellState::Missed => due += 1,
                    _ => {}
                }
                Cell { date, state }
            })
            .collect();

        let month_label = days
            .iter()
            .find(|cell| cell.date.day() == 1 && cell.state != CellState::Outside)
            .and_then(|cell| MONTHS_SHORT.get(cell.date.month0() as usize).copied());

        weeks.push(Week { days, month_label });
        week_start = week_start + Days::new(7);
    }

    Heatmap { weeks, done, due }
}

fn state_of(
    date: NaiveDate,
    schedule: Schedule,
    dates: &BTreeSet<NaiveDate>,
    tracking_start: NaiveDate,
    range_start: NaiveDate,
    today: NaiveDate,
) -> CellState {
    if date < range_start {
        CellState::Outside
    } else if date > today {
        CellState::Future
    } else if dates.contains(&date) {
        CellState::Done
    } else if date < tracking_start {
        CellState::Untracked
    } else if !schedule.is_scheduled(date) {
        CellState::Unscheduled
    } else if date == today {
        CellState::Pending
    } else {
        CellState::Missed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Weekday;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    /// Jumat, 4 Desember 2026.
    fn today() -> NaiveDate {
        d(2026, 12, 4)
    }

    fn find(heatmap: &Heatmap, date: NaiveDate) -> CellState {
        heatmap
            .weeks
            .iter()
            .flat_map(|w| &w.days)
            .find(|c| c.date == date)
            .unwrap()
            .state
    }

    fn long_ago() -> NaiveDate {
        d(2020, 1, 1)
    }

    #[test]
    fn grid_is_made_of_full_weeks_starting_monday() {
        let heatmap = build(Schedule::DAILY, &BTreeSet::new(), long_ago(), today());
        assert!(heatmap.weeks.len() == 53 || heatmap.weeks.len() == 54);
        for week in &heatmap.weeks {
            assert_eq!(week.days.len(), 7);
            assert_eq!(week.days[0].date.weekday(), Weekday::Mon);
        }
    }

    #[test]
    fn exactly_365_days_are_inside_the_range() {
        let heatmap = build(Schedule::DAILY, &BTreeSet::new(), long_ago(), today());
        let inside = heatmap
            .weeks
            .iter()
            .flat_map(|w| &w.days)
            .filter(|c| !matches!(c.state, CellState::Outside | CellState::Future))
            .count();
        assert_eq!(inside, 365);
    }

    #[test]
    fn last_column_contains_today_followed_by_future_days() {
        let heatmap = build(Schedule::DAILY, &BTreeSet::new(), long_ago(), today());
        let last = heatmap.weeks.last().unwrap();
        // Hari ini Jumat: Sabtu dan Minggu adalah masa depan.
        assert_eq!(last.days[4].date, today());
        assert_eq!(last.days[5].state, CellState::Future);
        assert_eq!(last.days[6].state, CellState::Future);
    }

    #[test]
    fn cell_states() {
        let mwf = Schedule::from_weekdays(&[Weekday::Mon, Weekday::Wed, Weekday::Fri]).unwrap();
        let dates = BTreeSet::from([d(2026, 11, 30)]); // Senin selesai
        let heatmap = build(mwf, &dates, d(2026, 11, 23), today());

        assert_eq!(find(&heatmap, d(2026, 11, 30)), CellState::Done);
        assert_eq!(find(&heatmap, d(2026, 12, 2)), CellState::Missed); // Rabu
        assert_eq!(find(&heatmap, d(2026, 12, 3)), CellState::Unscheduled); // Kamis
        assert_eq!(find(&heatmap, today()), CellState::Pending); // Jumat, belum
        assert_eq!(find(&heatmap, d(2026, 11, 20)), CellState::Untracked); // sebelum mulai
    }

    #[test]
    fn completed_today_is_done_and_counted() {
        let dates = BTreeSet::from([today()]);
        let heatmap = build(Schedule::DAILY, &dates, today(), today());
        assert_eq!(find(&heatmap, today()), CellState::Done);
        assert_eq!((heatmap.done, heatmap.due), (1, 1));
    }

    #[test]
    fn pending_today_is_not_counted_as_due() {
        let dates = BTreeSet::from([d(2026, 12, 3)]);
        let heatmap = build(Schedule::DAILY, &dates, d(2026, 12, 3), today());
        assert_eq!((heatmap.done, heatmap.due), (1, 1));
    }

    #[test]
    fn missed_days_count_as_due() {
        // Mulai Senin 30 Nov, hanya Selasa selesai; hari ini Jumat belum.
        let dates = BTreeSet::from([d(2026, 12, 1)]);
        let heatmap = build(Schedule::DAILY, &dates, d(2026, 11, 30), today());
        // Sen (terlewat), Sel (selesai), Rab, Kam (terlewat) = 1 dari 4.
        assert_eq!((heatmap.done, heatmap.due), (1, 4));
    }

    #[test]
    fn checkins_older_than_365_days_are_outside() {
        let old = d(2025, 1, 1);
        let dates = BTreeSet::from([old]);
        let heatmap = build(Schedule::DAILY, &dates, old, today());
        assert_eq!(heatmap.done, 0);
        assert!(
            heatmap
                .weeks
                .iter()
                .flat_map(|w| &w.days)
                .all(|c| c.date != old || c.state == CellState::Outside)
        );
    }

    #[test]
    fn month_labels_mark_weeks_containing_the_first() {
        let heatmap = build(Schedule::DAILY, &BTreeSet::new(), long_ago(), today());
        let labels: Vec<&str> = heatmap.weeks.iter().filter_map(|w| w.month_label).collect();
        // Rentang 5 Des 2025 - 4 Des 2026: tanggal 1 dari Jan sampai Des 2026.
        assert_eq!(
            labels,
            vec![
                "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"
            ]
        );
    }

    #[test]
    fn range_across_new_year_and_leap_day() {
        // Hari ini 1 Maret 2028 (kabisat): 29 Feb 2028 ada di dalam rentang.
        let today = d(2028, 3, 1);
        let dates = BTreeSet::from([d(2028, 2, 29), d(2027, 12, 31), d(2028, 1, 1)]);
        let heatmap = build(Schedule::DAILY, &dates, long_ago(), today);
        assert_eq!(find(&heatmap, d(2028, 2, 29)), CellState::Done);
        assert_eq!(find(&heatmap, d(2027, 12, 31)), CellState::Done);
        assert_eq!(find(&heatmap, d(2028, 1, 1)), CellState::Done);
        assert_eq!(heatmap.done, 3);
    }
}
