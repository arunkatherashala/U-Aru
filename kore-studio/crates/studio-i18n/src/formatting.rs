//! Localized formatting for numbers, dates, times, and currency

use crate::translation::LanguageCode;
use serde::{Deserialize, Serialize};

/// Number formatting options
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NumberFormat {
    pub decimal_separator: char,
    pub thousands_separator: char,
    pub use_thousands_separator: bool,
    pub min_decimal_places: usize,
    pub max_decimal_places: usize,
}

impl NumberFormat {
    pub fn for_locale(language: LanguageCode) -> Self {
        match language {
            LanguageCode::De | LanguageCode::Fr | LanguageCode::Es | LanguageCode::It => {
                NumberFormat {
                    decimal_separator: ',',
                    thousands_separator: '.',
                    use_thousands_separator: true,
                    min_decimal_places: 2,
                    max_decimal_places: 2,
                }
            }
            _ => NumberFormat {
                decimal_separator: '.',
                thousands_separator: ',',
                use_thousands_separator: true,
                min_decimal_places: 2,
                max_decimal_places: 2,
            },
        }
    }

    pub fn format_integer(&self, value: i64) -> String {
        let abs_value = value.abs();
        let is_negative = value < 0;

        let str_value = abs_value.to_string();
        let mut result = String::new();

        if self.use_thousands_separator {
            let mut chars: Vec<char> = str_value.chars().collect();
            chars.reverse();

            for (i, ch) in chars.iter().enumerate() {
                if i > 0 && i % 3 == 0 {
                    result.insert(0, self.thousands_separator);
                }
                result.insert(0, *ch);
            }
        } else {
            result = str_value;
        }

        if is_negative {
            result.insert(0, '-');
        }

        result
    }

    pub fn format_float(&self, value: f64) -> String {
        let is_negative = value < 0.0;
        let abs_value = value.abs();

        let integer_part = abs_value.floor() as i64;
        let formatted_int = self.format_integer(if is_negative {
            -integer_part
        } else {
            integer_part
        });

        let decimal_part = abs_value - integer_part as f64;
        let decimal_places = (decimal_part * 10_f64.powi(self.max_decimal_places as i32)).round() as i64;

        if decimal_places == 0 {
            formatted_int
        } else {
            let decimal_str = format!("{:0width$}", decimal_places, width = self.max_decimal_places);
            let trimmed_decimal = decimal_str.trim_end_matches('0');
            let final_decimal = if trimmed_decimal.len() < self.min_decimal_places {
                format!("{:0width$}", decimal_places, width = self.min_decimal_places)
            } else {
                trimmed_decimal.to_string()
            };

            if final_decimal.is_empty() || final_decimal.parse::<i64>().unwrap_or(0) == 0 {
                formatted_int
            } else {
                format!("{}{}{}", formatted_int, self.decimal_separator, final_decimal)
            }
        }
    }

    pub fn format_percentage(&self, value: f64) -> String {
        format!("{}%", self.format_float(value * 100.0))
    }
}

/// Date formatting options
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DateFormat {
    ShortDate,
    MediumDate,
    LongDate,
    FullDate,
}

pub struct DateFormatter;

impl DateFormatter {
    pub fn format_date(language: LanguageCode, format: DateFormat, year: u16, month: u8, day: u8) -> String {
        match language {
            LanguageCode::De | LanguageCode::It => {
                match format {
                    DateFormat::ShortDate => format!("{:02}.{:02}.{:04}", day, month, year),
                    DateFormat::MediumDate => format!("{:02}. {} {}", day, Self::month_name_de(month), year),
                    DateFormat::LongDate => {
                        format!("{}, {} {} {}", Self::weekday_name_de(1), day, Self::month_name_de(month), year)
                    }
                    DateFormat::FullDate => format!(
                        "{}, {} {} {}",
                        Self::weekday_name_full_de(1),
                        day,
                        Self::month_name_de(month),
                        year
                    ),
                }
            }
            LanguageCode::Fr => {
                match format {
                    DateFormat::ShortDate => format!("{:02}/{:02}/{:04}", day, month, year),
                    DateFormat::MediumDate => format!("{:02} {} {}", day, Self::month_name_fr(month), year),
                    DateFormat::LongDate => {
                        format!("{} {} {} {}", Self::weekday_name_fr(1), day, Self::month_name_fr(month), year)
                    }
                    DateFormat::FullDate => format!(
                        "{} {} {} {}",
                        Self::weekday_name_full_fr(1),
                        day,
                        Self::month_name_fr(month),
                        year
                    ),
                }
            }
            _ => {
                match format {
                    DateFormat::ShortDate => format!("{:02}/{:02}/{:04}", month, day, year),
                    DateFormat::MediumDate => format!("{} {:02}, {}", Self::month_name_en(month), day, year),
                    DateFormat::LongDate => {
                        format!("{}, {} {:02}, {}", Self::weekday_name_en(1), Self::month_name_en(month), day, year)
                    }
                    DateFormat::FullDate => format!(
                        "{}, {} {:02}, {}",
                        Self::weekday_name_full_en(1),
                        Self::month_name_en(month),
                        day,
                        year
                    ),
                }
            }
        }
    }

    fn month_name_en(month: u8) -> &'static str {
        match month {
            1 => "January",
            2 => "February",
            3 => "March",
            4 => "April",
            5 => "May",
            6 => "June",
            7 => "July",
            8 => "August",
            9 => "September",
            10 => "October",
            11 => "November",
            12 => "December",
            _ => "Invalid",
        }
    }

    fn month_name_de(month: u8) -> &'static str {
        match month {
            1 => "Januar",
            2 => "Februar",
            3 => "März",
            4 => "April",
            5 => "Mai",
            6 => "Juni",
            7 => "Juli",
            8 => "August",
            9 => "September",
            10 => "Oktober",
            11 => "November",
            12 => "Dezember",
            _ => "Ungültig",
        }
    }

    fn month_name_fr(month: u8) -> &'static str {
        match month {
            1 => "janvier",
            2 => "février",
            3 => "mars",
            4 => "avril",
            5 => "mai",
            6 => "juin",
            7 => "juillet",
            8 => "août",
            9 => "septembre",
            10 => "octobre",
            11 => "novembre",
            12 => "décembre",
            _ => "invalide",
        }
    }

    fn weekday_name_en(day: u8) -> &'static str {
        match day {
            1 => "Mon",
            2 => "Tue",
            3 => "Wed",
            4 => "Thu",
            5 => "Fri",
            6 => "Sat",
            7 => "Sun",
            _ => "Invalid",
        }
    }

    fn weekday_name_full_en(day: u8) -> &'static str {
        match day {
            1 => "Monday",
            2 => "Tuesday",
            3 => "Wednesday",
            4 => "Thursday",
            5 => "Friday",
            6 => "Saturday",
            7 => "Sunday",
            _ => "Invalid",
        }
    }

    fn weekday_name_de(day: u8) -> &'static str {
        match day {
            1 => "Mo",
            2 => "Di",
            3 => "Mi",
            4 => "Do",
            5 => "Fr",
            6 => "Sa",
            7 => "So",
            _ => "Ungültig",
        }
    }

    fn weekday_name_full_de(day: u8) -> &'static str {
        match day {
            1 => "Montag",
            2 => "Dienstag",
            3 => "Mittwoch",
            4 => "Donnerstag",
            5 => "Freitag",
            6 => "Samstag",
            7 => "Sonntag",
            _ => "Ungültig",
        }
    }

    fn weekday_name_fr(day: u8) -> &'static str {
        match day {
            1 => "lun",
            2 => "mar",
            3 => "mer",
            4 => "jeu",
            5 => "ven",
            6 => "sam",
            7 => "dim",
            _ => "invalide",
        }
    }

    fn weekday_name_full_fr(day: u8) -> &'static str {
        match day {
            1 => "lundi",
            2 => "mardi",
            3 => "mercredi",
            4 => "jeudi",
            5 => "vendredi",
            6 => "samedi",
            7 => "dimanche",
            _ => "invalide",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_number_format_english() {
        let fmt = NumberFormat::for_locale(LanguageCode::EnUS);
        assert_eq!(fmt.decimal_separator, '.');
        assert_eq!(fmt.thousands_separator, ',');
    }

    #[test]
    fn test_number_format_german() {
        let fmt = NumberFormat::for_locale(LanguageCode::De);
        assert_eq!(fmt.decimal_separator, ',');
        assert_eq!(fmt.thousands_separator, '.');
    }

    #[test]
    fn test_format_integer_en() {
        let fmt = NumberFormat::for_locale(LanguageCode::EnUS);
        assert_eq!(fmt.format_integer(1000), "1,000");
        assert_eq!(fmt.format_integer(1000000), "1,000,000");
        assert_eq!(fmt.format_integer(100), "100");
        assert_eq!(fmt.format_integer(-1000), "-1,000");
    }

    #[test]
    fn test_format_integer_de() {
        let fmt = NumberFormat::for_locale(LanguageCode::De);
        assert_eq!(fmt.format_integer(1000), "1.000");
        assert_eq!(fmt.format_integer(1000000), "1.000.000");
    }

    #[test]
    fn test_format_float_en() {
        let fmt = NumberFormat::for_locale(LanguageCode::EnUS);
        let result = fmt.format_float(1000.50);
        assert!(result.contains(".") && result.contains(","));
    }

    #[test]
    fn test_format_float_de() {
        let fmt = NumberFormat::for_locale(LanguageCode::De);
        let result = fmt.format_float(1000.50);
        assert!(result.contains(","));
    }

    #[test]
    fn test_format_percentage_en() {
        let fmt = NumberFormat::for_locale(LanguageCode::EnUS);
        let result = fmt.format_percentage(0.50);
        assert!(result.contains("%"));
    }

    #[test]
    fn test_format_percentage_de() {
        let fmt = NumberFormat::for_locale(LanguageCode::De);
        let result = fmt.format_percentage(0.50);
        assert!(result.contains("%"));
    }

    #[test]
    fn test_date_formatter_short_en() {
        let result = DateFormatter::format_date(LanguageCode::EnUS, DateFormat::ShortDate, 2026, 12, 27);
        assert_eq!(result, "12/27/2026");
    }

    #[test]
    fn test_date_formatter_short_de() {
        let result = DateFormatter::format_date(LanguageCode::De, DateFormat::ShortDate, 2026, 12, 27);
        assert_eq!(result, "27.12.2026");
    }

    #[test]
    fn test_date_formatter_short_fr() {
        let result = DateFormatter::format_date(LanguageCode::Fr, DateFormat::ShortDate, 2026, 12, 27);
        assert_eq!(result, "27/12/2026");
    }

    #[test]
    fn test_date_formatter_medium_en() {
        let result = DateFormatter::format_date(LanguageCode::EnUS, DateFormat::MediumDate, 2026, 1, 15);
        assert!(result.contains("January"));
    }

    #[test]
    fn test_date_formatter_medium_de() {
        let result = DateFormatter::format_date(LanguageCode::De, DateFormat::MediumDate, 2026, 1, 15);
        assert!(result.contains("Januar"));
    }

    #[test]
    fn test_date_formatter_medium_fr() {
        let result = DateFormatter::format_date(LanguageCode::Fr, DateFormat::MediumDate, 2026, 1, 15);
        assert!(result.contains("janvier"));
    }

    #[test]
    fn test_number_format_no_thousands_separator() {
        let mut fmt = NumberFormat::for_locale(LanguageCode::EnUS);
        fmt.use_thousands_separator = false;
        assert_eq!(fmt.format_integer(1000000), "1000000");
    }

    #[test]
    fn test_format_zero() {
        let fmt = NumberFormat::for_locale(LanguageCode::EnUS);
        assert_eq!(fmt.format_integer(0), "0");
        assert_eq!(fmt.format_float(0.0), "0");
    }

    #[test]
    fn test_format_negative_numbers() {
        let fmt = NumberFormat::for_locale(LanguageCode::EnUS);
        assert_eq!(fmt.format_integer(-1), "-1");
        assert_eq!(fmt.format_integer(-1000), "-1,000");
    }

    #[test]
    fn test_all_months_en() {
        for month in 1..=12 {
            let result = DateFormatter::format_date(LanguageCode::EnUS, DateFormat::MediumDate, 2026, month, 1);
            assert!(!result.contains("Invalid"));
        }
    }

    #[test]
    fn test_all_months_de() {
        for month in 1..=12 {
            let result = DateFormatter::format_date(LanguageCode::De, DateFormat::MediumDate, 2026, month, 1);
            assert!(!result.contains("Ungültig"));
        }
    }

    #[test]
    fn test_all_months_fr() {
        for month in 1..=12 {
            let result = DateFormatter::format_date(LanguageCode::Fr, DateFormat::MediumDate, 2026, month, 1);
            assert!(!result.contains("invalide"));
        }
    }
}
