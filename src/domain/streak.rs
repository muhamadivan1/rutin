//! Perhitungan streak sebuah habit.
//!
//! Aturan (lihat docs/PRD.md, F4):
//! 1. Streak = jumlah **hari terjadwal** berturut-turut yang diselesaikan.
//! 2. Hari yang tidak terjadwal dilewati: tidak memutus, tidak menambah.
//! 3. Jika hari ini terjadwal tetapi belum check-in, streak belum putus.
//! 4. Check-in di hari tak terjadwal atau di masa depan diabaikan.
//! 5. "Hari ini" ditentukan oleh pemanggil (lihat `domain::time::today`),
//!    sehingga fungsi ini murni dan mudah dites dengan tanggal apa pun.

use std::collections::BTreeSet;

use chrono::NaiveDate;

use super::schedule::Schedule;

/// Hasil perhitungan streak.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Streaks {
    /// Streak yang sedang berjalan sampai hari ini.
    pub current: u32,
    /// Streak terpanjang sepanjang riwayat.
    pub longest: u32,
}

/// Menghitung current streak dan longest streak.
///
/// * `schedule`: jadwal habit.
/// * `completed`: tanggal-tanggal check-in. Dipinjam (`&`), tidak diambil
///   alih, karena pemanggil mungkin masih membutuhkannya (misalnya heatmap).
/// * `today`: tanggal hari ini menurut WIB.
pub fn compute(schedule: Schedule, completed: &BTreeSet<NaiveDate>, today: NaiveDate) -> Streaks {
    // Mulai dari check-in terjadwal paling awal. BTreeSet selalu urut,
    // jadi elemen pertama yang cocok adalah yang paling lama.
    let Some(&first) = completed
        .range(..=today)
        .find(|date| schedule.is_scheduled(**date))
    else {
        return Streaks::default();
    };

    let mut run: u32 = 0;
    let mut longest: u32 = 0;

    for date in first.iter_days().take_while(|date| *date <= today) {
        if !schedule.is_scheduled(date) {
            continue; // aturan 2: hari libur habit dilewati
        }

        if completed.contains(&date) {
            run += 1;
            longest = longest.max(run);
        } else if date < today {
            run = 0; // hari terjadwal yang sudah lewat tanpa check-in
        }
        // date == today tanpa check-in: aturan 3, belum putus.
    }

    Streaks {
        current: run,
        longest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Datelike, Weekday};

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    /// Semua tanggal dari `start` sampai `end` (inklusif).
    fn range(start: NaiveDate, end: NaiveDate) -> BTreeSet<NaiveDate> {
        start.iter_days().take_while(|x| *x <= end).collect()
    }

    fn mon_wed_fri() -> Schedule {
        Schedule::from_weekdays(&[Weekday::Mon, Weekday::Wed, Weekday::Fri]).unwrap()
    }

    fn streaks(current: u32, longest: u32) -> Streaks {
        Streaks { current, longest }
    }

    // Kamis, 3 Desember 2026 dipakai sebagai "hari ini" di banyak test.
    fn today() -> NaiveDate {
        d(2026, 12, 3)
    }

    #[test]
    fn calendar_sanity_check() {
        assert_eq!(today().weekday(), Weekday::Thu);
        assert_eq!(d(2026, 11, 30).weekday(), Weekday::Mon);
        assert_eq!(d(2025, 12, 29).weekday(), Weekday::Mon);
        assert_eq!(d(2026, 1, 5).weekday(), Weekday::Mon);
    }

    // ---------- Streak biasa ----------

    #[test]
    fn no_checkins_means_zero() {
        let result = compute(Schedule::DAILY, &BTreeSet::new(), today());
        assert_eq!(result, streaks(0, 0));
    }

    #[test]
    fn consecutive_days_including_today() {
        let done = range(d(2026, 11, 29), today()); // 29 Nov - 3 Des = 5 hari
        assert_eq!(compute(Schedule::DAILY, &done, today()), streaks(5, 5));
    }

    #[test]
    fn today_not_checked_in_yet_does_not_break_streak() {
        let done = range(d(2026, 11, 29), d(2026, 12, 2)); // sampai kemarin
        assert_eq!(compute(Schedule::DAILY, &done, today()), streaks(4, 4));
    }

    #[test]
    fn single_checkin_today() {
        let done = BTreeSet::from([today()]);
        assert_eq!(compute(Schedule::DAILY, &done, today()), streaks(1, 1));
    }

    // ---------- Streak putus ----------

    #[test]
    fn missed_day_resets_current_but_keeps_longest() {
        // 20-27 Nov (8 hari), bolong 28 Nov - 1 Des, lalu 2-3 Des.
        let mut done = range(d(2026, 11, 20), d(2026, 11, 27));
        done.extend(range(d(2026, 12, 2), today()));
        assert_eq!(compute(Schedule::DAILY, &done, today()), streaks(2, 8));
    }

    #[test]
    fn missed_yesterday_and_not_yet_today_means_zero() {
        let done = range(d(2026, 11, 28), d(2026, 12, 1)); // 2 Des bolong
        assert_eq!(compute(Schedule::DAILY, &done, today()), streaks(0, 4));
    }

    #[test]
    fn old_checkins_only_give_longest() {
        let done = range(d(2026, 1, 1), d(2026, 1, 10));
        assert_eq!(compute(Schedule::DAILY, &done, today()), streaks(0, 10));
    }

    // ---------- Hari tidak terjadwal ----------

    #[test]
    fn unscheduled_days_do_not_break_streak() {
        // Sen 23, Rab 25, Jum 27, Sen 30 Nov, Rab 2 Des. Hari ini Kamis (libur).
        let done = BTreeSet::from([
            d(2026, 11, 23),
            d(2026, 11, 25),
            d(2026, 11, 27),
            d(2026, 11, 30),
            d(2026, 12, 2),
        ]);
        assert_eq!(compute(mon_wed_fri(), &done, today()), streaks(5, 5));
    }

    #[test]
    fn missed_scheduled_day_breaks_even_if_today_is_unscheduled() {
        // Rabu 2 Des terlewat, hari ini Kamis (libur) -> streak sudah putus.
        let done = BTreeSet::from([
            d(2026, 11, 23),
            d(2026, 11, 25),
            d(2026, 11, 27),
            d(2026, 11, 30),
        ]);
        assert_eq!(compute(mon_wed_fri(), &done, today()), streaks(0, 4));
    }

    #[test]
    fn scheduled_today_not_done_after_unscheduled_gap() {
        // Hari ini Jumat 4 Des, belum check-in. Kamis libur.
        let done = BTreeSet::from([d(2026, 11, 30), d(2026, 12, 2)]);
        assert_eq!(compute(mon_wed_fri(), &done, d(2026, 12, 4)), streaks(2, 2));
    }

    #[test]
    fn checkin_on_unscheduled_day_is_ignored() {
        // Selasa 1 Des bukan jadwal, jadi tidak menambah streak.
        let done = BTreeSet::from([d(2026, 11, 30), d(2026, 12, 1), d(2026, 12, 2)]);
        assert_eq!(compute(mon_wed_fri(), &done, today()), streaks(2, 2));
    }

    #[test]
    fn only_unscheduled_checkins_means_zero() {
        let done = BTreeSet::from([d(2026, 12, 1)]); // Selasa
        assert_eq!(compute(mon_wed_fri(), &done, today()), streaks(0, 0));
    }

    // ---------- Pergantian bulan dan tahun ----------

    #[test]
    fn streak_continues_across_month_boundary() {
        let done = range(d(2026, 1, 30), d(2026, 2, 2));
        assert_eq!(
            compute(Schedule::DAILY, &done, d(2026, 2, 2)),
            streaks(4, 4)
        );
    }

    #[test]
    fn february_in_non_leap_year_has_no_29th() {
        // 2026 bukan kabisat: 28 Feb langsung ke 1 Mar.
        let done = BTreeSet::from([d(2026, 2, 27), d(2026, 2, 28), d(2026, 3, 1)]);
        assert_eq!(
            compute(Schedule::DAILY, &done, d(2026, 3, 1)),
            streaks(3, 3)
        );
    }

    #[test]
    fn february_29_in_leap_year_must_be_checked_in() {
        // 2028 kabisat: melewatkan 29 Feb memutus streak.
        let skipped = BTreeSet::from([d(2028, 2, 28), d(2028, 3, 1)]);
        assert_eq!(
            compute(Schedule::DAILY, &skipped, d(2028, 3, 1)),
            streaks(1, 1)
        );

        let full = BTreeSet::from([d(2028, 2, 28), d(2028, 2, 29), d(2028, 3, 1)]);
        assert_eq!(
            compute(Schedule::DAILY, &full, d(2028, 3, 1)),
            streaks(3, 3)
        );
    }

    #[test]
    fn streak_continues_across_year_boundary() {
        let done = range(d(2025, 12, 30), d(2026, 1, 2));
        assert_eq!(
            compute(Schedule::DAILY, &done, d(2026, 1, 2)),
            streaks(4, 4)
        );
    }

    #[test]
    fn weekly_streak_across_year_boundary() {
        // Hanya Senin: 22 Des 2025, 29 Des 2025, 5 Jan 2026. Hari ini Rabu 7 Jan.
        let monday_only = Schedule::from_weekdays(&[Weekday::Mon]).unwrap();
        let done = BTreeSet::from([d(2025, 12, 22), d(2025, 12, 29), d(2026, 1, 5)]);
        assert_eq!(compute(monday_only, &done, d(2026, 1, 7)), streaks(3, 3));
    }

    // ---------- Check-in dibatalkan ----------

    #[test]
    fn cancelling_a_middle_checkin_splits_the_streak() {
        let mut done = range(d(2026, 11, 29), today());
        assert_eq!(compute(Schedule::DAILY, &done, today()), streaks(5, 5));

        done.remove(&d(2026, 12, 1)); // batalkan check-in 1 Des
        assert_eq!(compute(Schedule::DAILY, &done, today()), streaks(2, 2));
    }

    #[test]
    fn cancelling_todays_checkin_returns_to_yesterdays_streak() {
        let mut done = range(d(2026, 11, 29), today());
        done.remove(&today());
        // Bukan 0: hari ini belum berakhir, jadi streak belum putus.
        assert_eq!(compute(Schedule::DAILY, &done, today()), streaks(4, 4));
    }

    #[test]
    fn cancelling_the_only_checkin_means_zero() {
        let mut done = BTreeSet::from([today()]);
        done.remove(&today());
        assert_eq!(compute(Schedule::DAILY, &done, today()), streaks(0, 0));
    }

    // ---------- Data aneh ----------

    #[test]
    fn future_checkins_are_ignored() {
        let done = range(d(2026, 12, 2), d(2026, 12, 6));
        assert_eq!(compute(Schedule::DAILY, &done, today()), streaks(2, 2));
    }
}
