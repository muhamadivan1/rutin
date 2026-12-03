//! Jadwal habit: hari apa saja habit harus dikerjakan.
//!
//! Disimpan sebagai bitmask 7 bit dalam satu angka `u8`:
//!
//! | Hari   | Sen | Sel | Rab | Kam | Jum | Sab | Min |
//! |--------|-----|-----|-----|-----|-----|-----|-----|
//! | Bit ke | 0   | 1   | 2   | 3   | 4   | 5   | 6   |
//! | Nilai  | 1   | 2   | 4   | 8   | 16  | 32  | 64  |
//!
//! Contoh: Senin + Rabu + Jumat = 1 + 4 + 16 = 21. Setiap hari = 127.

use chrono::{Datelike, NaiveDate, Weekday};

/// Error saat membuat jadwal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ScheduleError {
    #[error("pilih minimal satu hari")]
    Empty,
    #[error("nilai jadwal tidak valid: {0}")]
    InvalidBits(u8),
}

/// Jadwal mingguan sebuah habit.
///
/// Field `u8` sengaja privat: satu-satunya cara membuat `Schedule` adalah
/// lewat konstruktor yang memvalidasi, jadi jadwal kosong tidak mungkin ada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Schedule(u8);

const ALL_DAYS: u8 = 0b111_1111;

impl Schedule {
    /// Habit dikerjakan setiap hari.
    pub const DAILY: Schedule = Schedule(ALL_DAYS);

    /// Membuat jadwal dari nilai bitmask (misalnya dari database).
    pub fn from_bits(bits: u8) -> Result<Self, ScheduleError> {
        match bits {
            0 => Err(ScheduleError::Empty),
            b if b > ALL_DAYS => Err(ScheduleError::InvalidBits(b)),
            b => Ok(Schedule(b)),
        }
    }

    /// Membuat jadwal dari daftar hari (misalnya dari checkbox form).
    pub fn from_weekdays(days: &[Weekday]) -> Result<Self, ScheduleError> {
        let bits = days.iter().fold(0u8, |acc, day| acc | day_bit(*day));
        Self::from_bits(bits)
    }

    /// Nilai bitmask untuk disimpan ke database.
    pub fn bits(self) -> u8 {
        self.0
    }

    /// Apakah jadwal ini mencakup setiap hari?
    pub fn is_daily(self) -> bool {
        self.0 == ALL_DAYS
    }

    /// Apakah hari `day` termasuk jadwal?
    pub fn includes(self, day: Weekday) -> bool {
        self.0 & day_bit(day) != 0
    }

    /// Apakah tanggal `date` adalah hari terjadwal?
    pub fn is_scheduled(self, date: NaiveDate) -> bool {
        self.includes(date.weekday())
    }

    /// Daftar hari terjadwal, urut Senin sampai Minggu.
    pub fn weekdays(self) -> Vec<Weekday> {
        WEEK.iter().copied().filter(|d| self.includes(*d)).collect()
    }

    /// Keterangan jadwal untuk ditampilkan, misalnya "Setiap hari"
    /// atau "Sen, Rab, Jum".
    pub fn label(self) -> String {
        match self.0 {
            ALL_DAYS => "Setiap hari".to_string(),
            WORKDAYS => "Hari kerja (Sen–Jum)".to_string(),
            WEEKEND => "Akhir pekan".to_string(),
            _ => self
                .weekdays()
                .into_iter()
                .map(weekday_short)
                .collect::<Vec<_>>()
                .join(", "),
        }
    }
}

const WORKDAYS: u8 = 0b001_1111;
const WEEKEND: u8 = 0b110_0000;

/// Kode hari untuk form HTML: "mon", "tue", ... "sun".
pub fn weekday_code(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => "mon",
        Weekday::Tue => "tue",
        Weekday::Wed => "wed",
        Weekday::Thu => "thu",
        Weekday::Fri => "fri",
        Weekday::Sat => "sat",
        Weekday::Sun => "sun",
    }
}

/// Kebalikan dari `weekday_code`. `None` jika kodenya tidak dikenal.
pub fn weekday_from_code(code: &str) -> Option<Weekday> {
    WEEK.into_iter().find(|day| weekday_code(*day) == code)
}

/// Nama hari singkat dalam Bahasa Indonesia.
pub fn weekday_short(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => "Sen",
        Weekday::Tue => "Sel",
        Weekday::Wed => "Rab",
        Weekday::Thu => "Kam",
        Weekday::Fri => "Jum",
        Weekday::Sat => "Sab",
        Weekday::Sun => "Min",
    }
}

/// Nama hari lengkap dalam Bahasa Indonesia.
pub fn weekday_long(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => "Senin",
        Weekday::Tue => "Selasa",
        Weekday::Wed => "Rabu",
        Weekday::Thu => "Kamis",
        Weekday::Fri => "Jumat",
        Weekday::Sat => "Sabtu",
        Weekday::Sun => "Minggu",
    }
}

/// Urutan hari dalam seminggu, dimulai Senin.
pub const WEEK: [Weekday; 7] = [
    Weekday::Mon,
    Weekday::Tue,
    Weekday::Wed,
    Weekday::Thu,
    Weekday::Fri,
    Weekday::Sat,
    Weekday::Sun,
];

/// Bit untuk satu hari: Senin = 1, Selasa = 2, Rabu = 4, dan seterusnya.
fn day_bit(day: Weekday) -> u8 {
    1 << day.num_days_from_monday()
}

#[cfg(test)]
mod tests {
    use super::*;
    use Weekday::*;

    #[test]
    fn mon_wed_fri_is_21() {
        let schedule = Schedule::from_weekdays(&[Mon, Wed, Fri]).unwrap();
        assert_eq!(schedule.bits(), 21);
        assert!(!schedule.is_daily());
    }

    #[test]
    fn daily_includes_every_day() {
        assert!(WEEK.iter().all(|d| Schedule::DAILY.includes(*d)));
        assert!(Schedule::DAILY.is_daily());
        assert_eq!(Schedule::DAILY.bits(), 127);
    }

    #[test]
    fn includes_only_selected_days() {
        let schedule = Schedule::from_weekdays(&[Mon, Wed, Fri]).unwrap();
        assert!(schedule.includes(Mon));
        assert!(!schedule.includes(Tue));
        assert!(schedule.includes(Wed));
        assert!(!schedule.includes(Sun));
    }

    #[test]
    fn duplicate_days_are_counted_once() {
        let schedule = Schedule::from_weekdays(&[Mon, Mon, Mon]).unwrap();
        assert_eq!(schedule.bits(), 1);
    }

    #[test]
    fn empty_schedule_is_rejected() {
        assert_eq!(Schedule::from_weekdays(&[]), Err(ScheduleError::Empty));
        assert_eq!(Schedule::from_bits(0), Err(ScheduleError::Empty));
    }

    #[test]
    fn bits_above_127_are_rejected() {
        assert_eq!(
            Schedule::from_bits(128),
            Err(ScheduleError::InvalidBits(128))
        );
    }

    #[test]
    fn is_scheduled_uses_the_date_weekday() {
        let schedule = Schedule::from_weekdays(&[Mon]).unwrap();
        let monday = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        let tuesday = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        assert!(schedule.is_scheduled(monday));
        assert!(!schedule.is_scheduled(tuesday));
    }

    #[test]
    fn labels_in_indonesian() {
        assert_eq!(Schedule::DAILY.label(), "Setiap hari");
        let mwf = Schedule::from_weekdays(&[Mon, Wed, Fri]).unwrap();
        assert_eq!(mwf.label(), "Sen, Rab, Jum");
        let workdays = Schedule::from_weekdays(&[Mon, Tue, Wed, Thu, Fri]).unwrap();
        assert_eq!(workdays.label(), "Hari kerja (Sen–Jum)");
        let weekend = Schedule::from_weekdays(&[Sat, Sun]).unwrap();
        assert_eq!(weekend.label(), "Akhir pekan");
    }

    #[test]
    fn weekday_codes_round_trip() {
        for day in WEEK {
            assert_eq!(weekday_from_code(weekday_code(day)), Some(day));
        }
        assert_eq!(weekday_from_code("senin"), None);
    }

    #[test]
    fn weekdays_round_trip() {
        let schedule = Schedule::from_weekdays(&[Fri, Mon, Wed]).unwrap();
        assert_eq!(schedule.weekdays(), vec![Mon, Wed, Fri]);
    }
}
