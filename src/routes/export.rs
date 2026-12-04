//! Ekspor riwayat check-in ke CSV.
//!
//! | Method | URL          | Fungsi                                   |
//! |--------|--------------|------------------------------------------|
//! | GET    | /export.csv  | unduh semua check-in milik pengguna      |
//!
//! Satu baris per check-in, urut dari tanggal paling lama. File bisa dibuka
//! di Excel, Google Sheets, atau LibreOffice.

use std::collections::{BTreeSet, HashMap};

use anyhow::Context;
use axum::extract::State;
use axum::http::header;
use axum::response::IntoResponse;
use chrono::{Datelike, NaiveDate};

use crate::auth::AuthUser;
use crate::db::checkins;
use crate::db::habits::{self, Habit};
use crate::domain::schedule::weekday_long;
use crate::domain::time;
use crate::error::AppResult;
use crate::state::AppState;

/// Penanda UTF-8 di awal file. Tanpa ini Excel menebak encoding yang salah
/// dan emoji serta huruf non-ASCII tampil sebagai karakter aneh.
const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";

const HEADER: [&str; 5] = ["tanggal", "hari", "habit", "ikon", "jadwal"];

/// GET /export.csv
pub async fn checkins_csv(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> AppResult<impl IntoResponse> {
    let habits = habits::list_for_user(&state.db, user.id).await?;
    let dates = checkins::dates_for_user(&state.db, user.id).await?;
    let body = build_csv(&habits, &dates)?;

    let filename = format!("rutin-checkin-{}.csv", time::today());
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            // `attachment`: browser mengunduh file, bukan menampilkannya.
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{filename}\""),
            ),
            // Data pribadi: jangan disimpan cache browser atau proxy.
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        body,
    ))
}

/// Menyusun isi file CSV. Fungsi murni, jadi mudah dites tanpa HTTP.
pub fn build_csv(
    habits: &[Habit],
    dates: &HashMap<i64, BTreeSet<NaiveDate>>,
) -> anyhow::Result<Vec<u8>> {
    // (tanggal, urutan habit) supaya hasil urut per tanggal, lalu sesuai
    // urutan habit di halaman.
    let mut rows: Vec<(NaiveDate, usize)> = habits
        .iter()
        .enumerate()
        .flat_map(|(index, habit)| {
            dates
                .get(&habit.id)
                .into_iter()
                .flatten()
                .map(move |date| (*date, index))
        })
        .collect();
    rows.sort_unstable();

    let mut writer = csv::Writer::from_writer(UTF8_BOM.to_vec());
    writer.write_record(HEADER)?;
    for (date, index) in rows {
        let Some(habit) = habits.get(index) else {
            continue;
        };
        writer.write_record([
            date.to_string(),
            weekday_long(date.weekday()).to_string(),
            neutralize_formula(&habit.name),
            habit.icon.clone(),
            habit.schedule.label(),
        ])?;
    }
    writer.into_inner().context("gagal menyelesaikan file CSV")
}

/// Mencegah *CSV injection*: teks yang diawali `=`, `+`, `-`, `@`, tab, atau
/// carriage return dianggap rumus oleh Excel. Nama habit seperti
/// `=HYPERLINK("http://...")` bisa dijalankan saat file dibuka, jadi diberi
/// awalan tanda kutip tunggal agar dibaca sebagai teks biasa.
fn neutralize_formula(value: &str) -> String {
    if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{value}")
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::habit::HabitColor;
    use crate::domain::schedule::Schedule;
    use chrono::{TimeZone, Utc};

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn habit(id: i64, name: &str) -> Habit {
        Habit {
            id,
            user_id: 1,
            name: name.to_string(),
            description: None,
            icon: "📚".to_string(),
            color: HabitColor::Blue,
            schedule: Schedule::DAILY,
            created_at: Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
            updated_at: Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
        }
    }

    fn to_text(bytes: Vec<u8>) -> String {
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn starts_with_bom_and_header() {
        let csv = to_text(build_csv(&[], &HashMap::new()).unwrap());
        assert_eq!(csv, "\u{feff}tanggal,hari,habit,ikon,jadwal\n");
    }

    #[test]
    fn rows_are_sorted_by_date_then_habit_order() {
        let habits = [habit(1, "Membaca"), habit(2, "Air")];
        let dates = HashMap::from([
            (1, BTreeSet::from([d(2026, 12, 2), d(2026, 12, 1)])),
            (2, BTreeSet::from([d(2026, 12, 1)])),
        ]);
        let csv = to_text(build_csv(&habits, &dates).unwrap());
        let lines: Vec<&str> = csv.lines().skip(1).collect();
        assert_eq!(
            lines,
            vec![
                "2026-12-01,Selasa,Membaca,📚,Setiap hari",
                "2026-12-01,Selasa,Air,📚,Setiap hari",
                "2026-12-02,Rabu,Membaca,📚,Setiap hari",
            ]
        );
    }

    #[test]
    fn commas_and_quotes_are_escaped() {
        let habits = [habit(1, "Baca, tulis \"rapi\"")];
        let dates = HashMap::from([(1, BTreeSet::from([d(2026, 12, 1)]))]);
        let csv = to_text(build_csv(&habits, &dates).unwrap());
        assert!(csv.contains(r#""Baca, tulis ""rapi""""#), "{csv}");
    }

    #[test]
    fn habits_without_checkins_are_skipped() {
        let habits = [habit(1, "Belum pernah")];
        let csv = to_text(build_csv(&habits, &HashMap::new()).unwrap());
        assert_eq!(csv.lines().count(), 1);
    }

    #[test]
    fn formulas_are_neutralized() {
        assert_eq!(neutralize_formula("=1+1"), "'=1+1");
        assert_eq!(neutralize_formula("+62"), "'+62");
        assert_eq!(neutralize_formula("-5 kg"), "'-5 kg");
        assert_eq!(neutralize_formula("@SUM(A1)"), "'@SUM(A1)");
        assert_eq!(neutralize_formula("Lari 5 km"), "Lari 5 km");
        assert_eq!(neutralize_formula("Turun 2-3 kg"), "Turun 2-3 kg");
    }
}
