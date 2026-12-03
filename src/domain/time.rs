//! Batas hari mengikuti zona waktu Asia/Jakarta (WIB, UTC+7).
//!
//! Server bisa berjalan di zona waktu apa pun (biasanya UTC di cloud), jadi
//! "hari ini" selalu dihitung dari waktu UTC lalu dikonversi ke WIB.
//! Mirip `config('app.timezone')` + `now()->toDateString()` di Laravel.

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use chrono_tz::Tz;

/// Zona waktu yang dipakai untuk menentukan batas hari.
pub const APP_TIMEZONE: Tz = chrono_tz::Asia::Jakarta;

/// Tanggal lokal (WIB) dari sebuah waktu UTC.
pub fn local_date(now: DateTime<Utc>) -> NaiveDate {
    now.with_timezone(&APP_TIMEZONE).date_naive()
}

/// Tanggal hari ini menurut WIB.
pub fn today() -> NaiveDate {
    local_date(Utc::now())
}

const MONTHS: [&str; 12] = [
    "Januari",
    "Februari",
    "Maret",
    "April",
    "Mei",
    "Juni",
    "Juli",
    "Agustus",
    "September",
    "Oktober",
    "November",
    "Desember",
];

/// Tanggal dalam format Indonesia, misalnya "Kamis, 3 Desember 2026".
pub fn format_date_long(date: NaiveDate) -> String {
    // month0() bernilai 0..=11, jadi indeks selalu valid; `get` dipakai
    // supaya tetap tidak ada kemungkinan panic.
    let month = MONTHS.get(date.month0() as usize).copied().unwrap_or("");
    format!(
        "{}, {} {} {}",
        super::schedule::weekday_long(date.weekday()),
        date.day(),
        month,
        date.year()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn utc(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, h, min, 0).unwrap()
    }

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn before_17_utc_is_still_same_day_in_jakarta() {
        // 16:59 UTC = 23:59 WIB
        assert_eq!(local_date(utc(2026, 12, 3, 16, 59)), date(2026, 12, 3));
    }

    #[test]
    fn at_17_utc_it_is_already_tomorrow_in_jakarta() {
        // 17:00 UTC = 00:00 WIB hari berikutnya
        assert_eq!(local_date(utc(2026, 12, 3, 17, 0)), date(2026, 12, 4));
    }

    #[test]
    fn formats_date_in_indonesian() {
        assert_eq!(
            format_date_long(date(2026, 12, 3)),
            "Kamis, 3 Desember 2026"
        );
        assert_eq!(format_date_long(date(2027, 1, 1)), "Jumat, 1 Januari 2027");
    }

    #[test]
    fn new_year_arrives_seven_hours_earlier_in_jakarta() {
        // 31 Des 18:00 UTC = 1 Jan 01:00 WIB
        assert_eq!(local_date(utc(2026, 12, 31, 18, 0)), date(2027, 1, 1));
    }
}
