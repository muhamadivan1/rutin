//! Form tambah/ubah habit: data mentah dari browser, validasinya, dan
//! data yang dibutuhkan template untuk menampilkan form.
//! Mirip `StoreHabitRequest` (FormRequest) di Laravel.

use chrono::Weekday;
use serde::Deserialize;

use crate::db::habits::{Habit, HabitInput};
use crate::domain::habit::{DEFAULT_ICON, HABIT_ICONS, HabitColor, is_allowed_icon};
use crate::domain::schedule::{Schedule, WEEK, weekday_code, weekday_from_code, weekday_short};

pub const MAX_NAME_CHARS: usize = 80;
pub const MAX_DESCRIPTION_CHARS: usize = 500;

/// Isi form persis seperti dikirim browser.
///
/// `#[serde(default)]` artinya field boleh tidak dikirim. Checkbox yang
/// tidak dicentang memang tidak dikirim sama sekali oleh browser.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct HabitForm {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub color: String,
    /// "daily" atau "custom".
    #[serde(default)]
    pub frequency: String,
    /// Kode hari yang dicentang: "mon", "wed", ...
    #[serde(default)]
    pub days: Vec<String>,
}

/// Pesan error per field.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct HabitFormErrors {
    pub name: Option<String>,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub schedule: Option<String>,
}

impl HabitForm {
    /// Isi form awal untuk habit baru.
    pub fn blank() -> Self {
        Self {
            icon: DEFAULT_ICON.to_string(),
            color: HabitColor::default().as_str().to_string(),
            frequency: "daily".to_string(),
            ..Self::default()
        }
    }

    /// Isi form dari habit yang sudah ada (untuk halaman ubah).
    pub fn from_habit(habit: &Habit) -> Self {
        Self {
            name: habit.name.clone(),
            description: habit.description.clone().unwrap_or_default(),
            icon: habit.icon.clone(),
            color: habit.color.as_str().to_string(),
            frequency: if habit.schedule.is_daily() {
                "daily"
            } else {
                "custom"
            }
            .to_string(),
            days: habit
                .schedule
                .weekdays()
                .into_iter()
                .map(|day| weekday_code(day).to_string())
                .collect(),
        }
    }

    fn is_daily(&self) -> bool {
        self.frequency != "custom"
    }

    /// Mengubah isi form menjadi `HabitInput` yang valid, atau daftar error.
    pub fn validate(&self) -> Result<HabitInput, HabitFormErrors> {
        let mut errors = HabitFormErrors::default();

        let name = self.name.trim();
        if name.is_empty() {
            errors.name = Some("Nama habit wajib diisi.".into());
        } else if name.chars().count() > MAX_NAME_CHARS {
            errors.name = Some(format!("Nama maksimal {MAX_NAME_CHARS} karakter."));
        }

        let description = self.description.trim();
        if description.chars().count() > MAX_DESCRIPTION_CHARS {
            errors.description = Some(format!(
                "Deskripsi maksimal {MAX_DESCRIPTION_CHARS} karakter."
            ));
        }

        let icon = if self.icon.is_empty() {
            DEFAULT_ICON
        } else {
            self.icon.as_str()
        };
        if !is_allowed_icon(icon) {
            errors.icon = Some("Pilih ikon dari daftar.".into());
        }

        let color = self.color.parse::<HabitColor>();
        if color.is_err() {
            errors.color = Some("Pilih warna dari daftar.".into());
        }

        let schedule = if self.is_daily() {
            Ok(Schedule::DAILY)
        } else {
            let days: Option<Vec<Weekday>> = self
                .days
                .iter()
                .map(|code| weekday_from_code(code))
                .collect();
            match days {
                Some(days) => Schedule::from_weekdays(&days)
                    .map_err(|_| "Pilih minimal satu hari.".to_string()),
                None => Err("Hari yang dipilih tidak valid.".to_string()),
            }
        };
        if let Err(message) = &schedule {
            errors.schedule = Some(message.clone());
        }

        // Semua field valid baru boleh membuat HabitInput.
        match (color, schedule) {
            (Ok(color), Ok(schedule)) if errors == HabitFormErrors::default() => Ok(HabitInput {
                name: name.to_string(),
                description: (!description.is_empty()).then(|| description.to_string()),
                icon: icon.to_string(),
                color,
                schedule,
            }),
            _ => Err(errors),
        }
    }
}

// ---------- Data untuk template ----------

pub struct IconOption {
    pub value: &'static str,
    pub selected: bool,
}

pub struct ColorOption {
    pub value: &'static str,
    pub label: &'static str,
    pub swatch: &'static str,
    pub selected: bool,
}

pub struct DayOption {
    pub code: &'static str,
    pub label: &'static str,
    pub checked: bool,
}

/// Pilihan-pilihan form beserta status terpilihnya, supaya template
/// cukup menulis `{% if option.selected %}checked{% endif %}`.
pub struct FormOptions {
    pub icons: Vec<IconOption>,
    pub colors: Vec<ColorOption>,
    pub days: Vec<DayOption>,
    pub daily: bool,
}

impl FormOptions {
    pub fn for_form(form: &HabitForm) -> Self {
        Self {
            icons: HABIT_ICONS
                .iter()
                .map(|icon| IconOption {
                    value: icon,
                    selected: form.icon == *icon,
                })
                .collect(),
            colors: HabitColor::ALL
                .iter()
                .map(|color| ColorOption {
                    value: color.as_str(),
                    label: color.label(),
                    swatch: color.solid_class(),
                    selected: form.color == color.as_str(),
                })
                .collect(),
            days: WEEK
                .iter()
                .map(|day| DayOption {
                    code: weekday_code(*day),
                    label: weekday_short(*day),
                    checked: form.days.iter().any(|code| code == weekday_code(*day)),
                })
                .collect(),
            daily: form.is_daily(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid() -> HabitForm {
        HabitForm {
            name: "  Olahraga  ".into(),
            description: "".into(),
            icon: "🏃".into(),
            color: "blue".into(),
            frequency: "custom".into(),
            days: vec!["mon".into(), "wed".into(), "fri".into()],
        }
    }

    #[test]
    fn valid_form_becomes_input() {
        let input = valid().validate().unwrap();
        assert_eq!(input.name, "Olahraga");
        assert_eq!(input.description, None);
        assert_eq!(input.color, HabitColor::Blue);
        assert_eq!(input.schedule.bits(), 21);
    }

    #[test]
    fn daily_ignores_checked_days() {
        let form = HabitForm {
            frequency: "daily".into(),
            ..valid()
        };
        assert!(form.validate().unwrap().schedule.is_daily());
    }

    #[test]
    fn custom_without_days_is_rejected() {
        let form = HabitForm {
            days: vec![],
            ..valid()
        };
        let errors = form.validate().unwrap_err();
        assert_eq!(errors.schedule.as_deref(), Some("Pilih minimal satu hari."));
    }

    #[test]
    fn unknown_day_code_is_rejected() {
        let form = HabitForm {
            days: vec!["senin".into()],
            ..valid()
        };
        assert!(form.validate().unwrap_err().schedule.is_some());
    }

    #[test]
    fn blank_and_long_names_are_rejected() {
        let blank = HabitForm {
            name: "   ".into(),
            ..valid()
        };
        assert!(blank.validate().unwrap_err().name.is_some());

        let long = HabitForm {
            name: "a".repeat(81),
            ..valid()
        };
        assert!(long.validate().unwrap_err().name.is_some());
    }

    #[test]
    fn long_description_is_rejected() {
        let form = HabitForm {
            description: "a".repeat(501),
            ..valid()
        };
        assert!(form.validate().unwrap_err().description.is_some());
    }

    #[test]
    fn icon_and_color_must_come_from_the_list() {
        let form = HabitForm {
            icon: "<script>".into(),
            color: "pink".into(),
            ..valid()
        };
        let errors = form.validate().unwrap_err();
        assert!(errors.icon.is_some());
        assert!(errors.color.is_some());
    }

    #[test]
    fn empty_icon_falls_back_to_default() {
        let form = HabitForm {
            icon: String::new(),
            ..valid()
        };
        assert_eq!(form.validate().unwrap().icon, DEFAULT_ICON);
    }

    #[test]
    fn blank_form_marks_defaults_as_selected() {
        let options = FormOptions::for_form(&HabitForm::blank());
        assert!(options.daily);
        assert!(
            options
                .icons
                .iter()
                .any(|i| i.selected && i.value == DEFAULT_ICON)
        );
        assert!(
            options
                .colors
                .iter()
                .any(|c| c.selected && c.value == "green")
        );
        assert!(options.days.iter().all(|d| !d.checked));
    }
}
