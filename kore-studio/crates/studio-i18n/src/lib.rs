//! Studio i18n - Comprehensive localization system for KORE Studio
//!
//! Provides translation management, locale-aware formatting, and character encoding support
//! for multi-language applications.

pub mod encoding;
pub mod formatting;
pub mod translation;

pub use encoding::{Encoding, StringValidator, TextDirection, TextNormalizer};
pub use formatting::{DateFormat, DateFormatter, NumberFormat};
pub use translation::{
    EnglishPlurals, FrenchPlurals, JapanesePlurals, LanguageCode, PluralForm, PluralRules,
    RussianPlurals, TranslationCatalog, TranslationManager,
};

#[cfg(test)]
mod integration_tests {
    use super::*;

    #[test]
    fn test_complete_workflow_english_ui() {
        let mut manager = TranslationManager::new();
        let mut en_catalog = TranslationCatalog::new(LanguageCode::EnUS);

        en_catalog.add_string("welcome", "Welcome to KORE Studio");
        en_catalog.add_string("exit", "Exit");
        en_catalog.add_plural("files", "one", "1 file");
        en_catalog.add_plural("files", "other", "{count} files");

        manager.register_catalog(en_catalog);
        manager.set_language(LanguageCode::EnUS);

        assert_eq!(
            manager.translate("welcome"),
            Some("Welcome to KORE Studio".to_string())
        );
        assert_eq!(manager.translate_plural("files", 1), Some("1 file".to_string()));
        assert_eq!(
            manager.translate_plural("files", 5),
            Some("{count} files".to_string())
        );
    }

    #[test]
    fn test_complete_workflow_german_ui() {
        let mut manager = TranslationManager::new();
        let mut de_catalog = TranslationCatalog::new(LanguageCode::De);

        de_catalog.add_string("welcome", "Willkommen bei KORE Studio");
        de_catalog.add_string("exit", "Beenden");
        de_catalog.add_plural("files", "one", "1 Datei");
        de_catalog.add_plural("files", "other", "{count} Dateien");

        manager.register_catalog(de_catalog);
        manager.set_language(LanguageCode::De);

        assert_eq!(
            manager.translate("welcome"),
            Some("Willkommen bei KORE Studio".to_string())
        );
    }

    #[test]
    fn test_complete_workflow_number_formatting() {
        let en_fmt = NumberFormat::for_locale(LanguageCode::EnUS);
        let de_fmt = NumberFormat::for_locale(LanguageCode::De);

        let value = 1234567.89;

        let en_formatted = en_fmt.format_float(value);
        let de_formatted = de_fmt.format_float(value);

        assert!(en_formatted.contains(","));
        assert!(de_formatted.contains("."));
    }

    #[test]
    fn test_complete_workflow_date_formatting() {
        let en_date =
            DateFormatter::format_date(LanguageCode::EnUS, DateFormat::ShortDate, 2026, 3, 15);
        let de_date =
            DateFormatter::format_date(LanguageCode::De, DateFormat::ShortDate, 2026, 3, 15);
        let fr_date =
            DateFormatter::format_date(LanguageCode::Fr, DateFormat::ShortDate, 2026, 3, 15);

        assert_ne!(en_date, de_date);
        assert_ne!(de_date, fr_date);
    }

    #[test]
    fn test_complete_workflow_text_processing() {
        let text = "Hello World";

        assert_eq!(TextNormalizer::word_count(text), 2);
        assert_eq!(TextNormalizer::grapheme_count(text), 11);
        assert_eq!(TextNormalizer::detect_direction(text), TextDirection::LTR);
    }

    #[test]
    fn test_complete_workflow_encoding_detection() {
        assert_eq!(
            Encoding::recommended_for_language(LanguageCode::ZhCN),
            Encoding::UTF8
        );
        assert_eq!(
            Encoding::recommended_for_language(LanguageCode::Ja),
            Encoding::UTF8
        );
    }

    #[test]
    fn test_complete_workflow_string_validation() {
        assert!(StringValidator::is_valid_email("user@example.com"));
        assert!(StringValidator::is_valid_url("https://example.com"));
        assert!(!StringValidator::is_empty_or_whitespace("text"));
    }

    #[test]
    fn test_complete_workflow_language_switching() {
        let mut manager = TranslationManager::new();

        let mut en_cat = TranslationCatalog::new(LanguageCode::EnUS);
        en_cat.add_string("hello", "Hello");
        manager.register_catalog(en_cat);

        let mut fr_cat = TranslationCatalog::new(LanguageCode::Fr);
        fr_cat.add_string("hello", "Bonjour");
        manager.register_catalog(fr_cat);

        manager.set_language(LanguageCode::EnUS);
        assert_eq!(manager.translate("hello"), Some("Hello".to_string()));

        manager.set_language(LanguageCode::Fr);
        assert_eq!(manager.translate("hello"), Some("Bonjour".to_string()));
    }

    #[test]
    fn test_complete_workflow_pluralization_english() {
        let mut catalog = TranslationCatalog::new(LanguageCode::EnUS);
        catalog.add_plural("item", "one", "one item");
        catalog.add_plural("item", "other", "many items");

        assert_eq!(catalog.get_plural("item", 1), Some("one item".to_string()));
        assert_eq!(catalog.get_plural("item", 0), Some("many items".to_string()));
        assert_eq!(catalog.get_plural("item", 100), Some("many items".to_string()));
    }

    #[test]
    fn test_complete_workflow_pluralization_russian() {
        let mut catalog = TranslationCatalog::new(LanguageCode::Ru);
        catalog.add_plural("file", "one", "файл");
        catalog.add_plural("file", "few", "файла");
        catalog.add_plural("file", "other", "файлов");

        assert_eq!(catalog.get_plural("file", 1), Some("файл".to_string()));
        assert_eq!(catalog.get_plural("file", 2), Some("файла".to_string()));
        assert_eq!(catalog.get_plural("file", 5), Some("файлов".to_string()));
    }

    #[test]
    fn test_complete_workflow_text_normalization() {
        let text = "Café";
        let normalized = TextNormalizer::remove_accents(text);
        assert_eq!(normalized, "Cafe");
    }

    #[test]
    fn test_complete_workflow_text_case_conversion() {
        let lower = "hello world";
        let title =
            TextNormalizer::to_titlecase_locale(lower, LanguageCode::EnUS);
        assert!(title.chars().next().unwrap().is_uppercase());
    }

    #[test]
    fn test_complete_workflow_multiple_languages_ui() {
        let mut manager = TranslationManager::new();

        for lang in [
            LanguageCode::EnUS,
            LanguageCode::De,
            LanguageCode::Fr,
            LanguageCode::Es,
        ] {
            let mut catalog = TranslationCatalog::new(lang);
            catalog.add_string("app_name", match lang {
                LanguageCode::EnUS => "KORE Studio",
                LanguageCode::De => "KORE Studio",
                LanguageCode::Fr => "KORE Studio",
                LanguageCode::Es => "KORE Studio",
                _ => "KORE Studio",
            });
            manager.register_catalog(catalog);
        }

        assert_eq!(manager.available_languages().len(), 4);
    }

    #[test]
    fn test_complete_workflow_formatting_prices() {
        let price = 1234.56;

        let en_fmt = NumberFormat::for_locale(LanguageCode::EnUS);
        let de_fmt = NumberFormat::for_locale(LanguageCode::De);

        let en_price = format!("${}", en_fmt.format_float(price));
        let de_price = format!("{}€", de_fmt.format_float(price));

        assert!(en_price.contains("."));
        assert!(de_price.contains(","));
    }

    #[test]
    fn test_complete_workflow_bidirectional_text() {
        let ltr_text = "Hello";
        let direction = TextNormalizer::detect_direction(ltr_text);
        assert_eq!(direction, TextDirection::LTR);
    }

    #[test]
    fn test_all_language_codes_roundtrip() {
        let languages = [
            LanguageCode::EnUS,
            LanguageCode::EnGB,
            LanguageCode::De,
            LanguageCode::Fr,
            LanguageCode::Es,
            LanguageCode::It,
            LanguageCode::Ja,
            LanguageCode::ZhCN,
            LanguageCode::ZhTW,
            LanguageCode::Ko,
            LanguageCode::Ru,
            LanguageCode::Pt,
            LanguageCode::PtBR,
        ];

        for lang in languages {
            let str_repr = lang.as_str();
            assert_eq!(LanguageCode::from_str(str_repr), Some(lang));
        }
    }

    #[test]
    fn test_locale_specific_number_formatting() {
        let locales = [
            (LanguageCode::EnUS, ','),
            (LanguageCode::De, '.'),
            (LanguageCode::Fr, '.'),
        ];

        for (locale, expected_thousands) in locales {
            let fmt = NumberFormat::for_locale(locale);
            assert_eq!(fmt.thousands_separator, expected_thousands);
        }
    }

    #[test]
    fn test_text_metrics_across_languages() {
        let en_text = "Hello World";
        let ja_text = "こんにちは世界";

        assert_eq!(TextNormalizer::word_count(en_text), 2);
        assert!(TextNormalizer::grapheme_count(ja_text) > 0);
    }
}
