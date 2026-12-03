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
    fn default_color_is_green() {
        assert_eq!(HabitColor::default(), HabitColor::Green);
    }
}
