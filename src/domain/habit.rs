//! Tipe-tipe pendukung habit.

use std::str::FromStr;

/// Warna habit, dipilih dari palet tetap supaya tampilan konsisten.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HabitColor {
    #[default]
    Green,
    Blue,
    Purple,
    Orange,
    Red,
    Gray,
}

/// Warna yang tidak dikenal (misalnya dari input form yang dimanipulasi).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("warna tidak dikenal: {0}")]
pub struct UnknownColor(pub String);

impl HabitColor {
    /// Semua warna, untuk ditampilkan sebagai pilihan di form.
    pub const ALL: [HabitColor; 6] = [
        HabitColor::Green,
        HabitColor::Blue,
        HabitColor::Purple,
        HabitColor::Orange,
        HabitColor::Red,
        HabitColor::Gray,
    ];

    /// Nilai yang disimpan di database dan dipakai di form.
    pub fn as_str(self) -> &'static str {
        match self {
            HabitColor::Green => "green",
            HabitColor::Blue => "blue",
            HabitColor::Purple => "purple",
            HabitColor::Orange => "orange",
            HabitColor::Red => "red",
            HabitColor::Gray => "gray",
        }
    }

    /// Kelas Tailwind untuk warna solid (lingkaran pilihan warna, heatmap).
    ///
    /// Nama kelas ditulis lengkap (bukan disusun dari potongan string)
    /// supaya tetap terdeteksi kalau nanti Tailwind di-build dengan CLI.
    pub fn solid_class(self) -> &'static str {
        match self {
            HabitColor::Green => "bg-emerald-500",
            HabitColor::Blue => "bg-sky-500",
            HabitColor::Purple => "bg-violet-500",
            HabitColor::Orange => "bg-amber-500",
            HabitColor::Red => "bg-rose-500",
            HabitColor::Gray => "bg-slate-500",
        }
    }

    /// Kelas Tailwind untuk latar lembut di belakang ikon habit.
    pub fn soft_class(self) -> &'static str {
        match self {
            HabitColor::Green => {
                "bg-emerald-100 ring-emerald-200 dark:bg-emerald-950 dark:ring-emerald-900"
            }
            HabitColor::Blue => "bg-sky-100 ring-sky-200 dark:bg-sky-950 dark:ring-sky-900",
            HabitColor::Purple => {
                "bg-violet-100 ring-violet-200 dark:bg-violet-950 dark:ring-violet-900"
            }
            HabitColor::Orange => {
                "bg-amber-100 ring-amber-200 dark:bg-amber-950 dark:ring-amber-900"
            }
            HabitColor::Red => "bg-rose-100 ring-rose-200 dark:bg-rose-950 dark:ring-rose-900",
            HabitColor::Gray => "bg-slate-100 ring-slate-200 dark:bg-slate-800 dark:ring-slate-700",
        }
    }

    /// Nama warna untuk ditampilkan ke pengguna.
    pub fn label(self) -> &'static str {
        match self {
            HabitColor::Green => "Hijau",
            HabitColor::Blue => "Biru",
            HabitColor::Purple => "Ungu",
            HabitColor::Orange => "Oranye",
            HabitColor::Red => "Merah",
            HabitColor::Gray => "Abu-abu",
        }
    }
}

/// Ikon yang bisa dipilih untuk habit.
pub const HABIT_ICONS: [&str; 24] = [
    "✅", "🏃", "💪", "🧘", "🚶", "🚴", "🏊", "😴", "💧", "🥗", "🍎", "☕", "📚", "📖", "✍️", "🧠",
    "💻", "🎯", "🎸", "🎨", "🌱", "🕌", "🧹", "💰",
];

/// Ikon bawaan jika pengguna tidak memilih.
pub const DEFAULT_ICON: &str = "✅";

/// Apakah `icon` ada di daftar ikon yang diizinkan?
pub fn is_allowed_icon(icon: &str) -> bool {
    HABIT_ICONS.contains(&icon)
}

/// Mengizinkan `"blue".parse::<HabitColor>()`.
impl FromStr for HabitColor {
    type Err = UnknownColor;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        HabitColor::ALL
            .into_iter()
            .find(|color| color.as_str() == s)
            .ok_or_else(|| UnknownColor(s.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_color_round_trips_through_str() {
        for color in HabitColor::ALL {
            assert_eq!(color.as_str().parse::<HabitColor>(), Ok(color));
        }
    }

    #[test]
    fn unknown_color_is_rejected() {
        assert_eq!(
            "pink".parse::<HabitColor>(),
            Err(UnknownColor("pink".to_string()))
        );
    }

    #[test]
    fn icon_whitelist() {
        assert!(is_allowed_icon(DEFAULT_ICON));
        assert!(is_allowed_icon("✍️")); // emoji 2 code point (dengan variation selector)
        assert!(!is_allowed_icon("<b>"));
        assert!(!is_allowed_icon(""));
    }

    #[test]
    fn default_color_is_green() {
        assert_eq!(HabitColor::default(), HabitColor::Green);
    }
}
