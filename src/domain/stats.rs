//! Statistik ringkas: kapan habit mulai dilacak dan persentase
//! penyelesaian minggu ini.

use std::collections::BTreeSet;
use std::ops::AddAssign;

use chrono::{Datelike, Days, NaiveDate};

use super::schedule::Schedule;

/// Tanggal habit mulai dilacak: tanggal dibuat, atau check-in pertama jika
/// lebih awal (misalnya data impor). Hari sebelumnya tidak dianggap terlewat.
pub fn tracking_start(created_on: NaiveDate, dates: &BTreeSet<NaiveDate>) -> NaiveDate {
    // BTreeSet terurut, jadi `first()` adalah tanggal paling awal.
    dates
        .first()
        .map_or(created_on, |&first| first.min(created_on))
}

/// Hitungan "selesai dari seharusnya".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub done: u32,
    pub due: u32,
}

impl Tally {
    /// 0 sampai 100, dibulatkan ke bawah. 0 jika belum ada yang jatuh tempo.
    pub fn percent(self) -> u32 {
        (self.done * 100).checked_div(self.due).unwrap_or(0)
    }
}

// Mengimplementasikan trait operator supaya bisa menulis `total += tally`.
impl AddAssign for Tally {
    fn add_assign(&mut self, other: Self) {
        self.done += other.done;
        self.due += other.due;
    }
}

/// Senin minggu ini (minggu dimulai hari Senin).
pub fn week_start(today: NaiveDate) -> NaiveDate {
    today - Days::new(u64::from(today.weekday().num_days_from_monday()))
}

/// Penyelesaian satu habit dari Senin minggu ini sampai hari ini.
///
/// Aturannya sama dengan heatmap: hari terjadwal yang sudah lewat dihitung,
/// hari ini hanya dihitung jika sudah selesai (belum terlambat), dan hari
/// sebelum `tracking_start` diabaikan.
pub fn week_completion(
    schedule: Schedule,
    dates: &BTreeSet<NaiveDate>,
    tracking_start: NaiveDate,
    today: NaiveDate,
) -> Tally {
    let start = week_start(today).max(tracking_start);
    let mut tally = Tally::default();

    for date in start.iter_days().take_while(|date| *date <= today) {
        if dates.contains(&date) {
            tally.done += 1;
            tally.due += 1;
        } else if schedule.is_scheduled(date) && date < today {
            tally.due += 1;
        }
    }
    tally
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Weekday;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    /// Jumat, 4 Desember 2026. Senin minggu ini: 30 November.
    fn today() -> NaiveDate {
        d(2026, 12, 4)
    }

    #[test]
    fn tracking_start_is_creation_date_without_checkins() {
        assert_eq!(
            tracking_start(d(2026, 12, 1), &BTreeSet::new()),
            d(2026, 12, 1)
        );
    }

    #[test]
    fn tracking_start_uses_earlier_checkin() {
        let dates = BTreeSet::from([d(2026, 11, 20), d(2026, 12, 2)]);
        assert_eq!(tracking_start(d(2026, 12, 1), &dates), d(2026, 11, 20));
    }

    #[test]
    fn week_starts_on_monday_across_month_boundary() {
        assert_eq!(week_start(today()), d(2026, 11, 30));
        assert_eq!(week_start(d(2026, 11, 30)), d(2026, 11, 30));
        // Minggu 3 Januari 2027 -> Senin 28 Desember 2026.
        assert_eq!(week_start(d(2027, 1, 3)), d(2026, 12, 28));
    }

    #[test]
    fn daily_habit_counts_past_days_and_skips_pending_today() {
        // Sen, Sel, Kam selesai; Rab terlewat; Jumat (hari ini) belum.
        let dates = BTreeSet::from([d(2026, 11, 30), d(2026, 12, 1), d(2026, 12, 3)]);
        let tally = week_completion(Schedule::DAILY, &dates, d(2026, 1, 1), today());
        assert_eq!(tally, Tally { done: 3, due: 4 });
        assert_eq!(tally.percent(), 75);
    }

    #[test]
    fn completed_today_counts() {
        let dates = BTreeSet::from([today()]);
        let tally = week_completion(Schedule::DAILY, &dates, today(), today());
        assert_eq!(tally, Tally { done: 1, due: 1 });
    }

    #[test]
    fn unscheduled_days_are_ignored() {
        let mwf = Schedule::from_weekdays(&[Weekday::Mon, Weekday::Wed, Weekday::Fri]).unwrap();
        let dates = BTreeSet::from([d(2026, 11, 30)]);
        // Senin selesai, Rabu terlewat, Selasa dan Kamis tidak terjadwal.
        let tally = week_completion(mwf, &dates, d(2026, 1, 1), today());
        assert_eq!(tally, Tally { done: 1, due: 2 });
    }

    #[test]
    fn days_before_tracking_start_are_ignored() {
        // Habit baru dibuat Kamis: Senin–Rabu tidak dihitung.
        let tally = week_completion(Schedule::DAILY, &BTreeSet::new(), d(2026, 12, 3), today());
        assert_eq!(tally, Tally { done: 0, due: 1 });
    }

    #[test]
    fn percent_of_nothing_due_is_zero() {
        assert_eq!(Tally::default().percent(), 0);
    }

    #[test]
    fn tallies_can_be_summed() {
        let mut total = Tally::default();
        total += Tally { done: 1, due: 2 };
        total += Tally { done: 3, due: 3 };
        assert_eq!(total, Tally { done: 4, due: 5 });
        assert_eq!(total.percent(), 80);
    }
}
