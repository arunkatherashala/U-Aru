//! Translation system for KORE Studio supporting multiple languages and pluralization rules

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Supported language codes following BCP 47 standard
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LanguageCode {
    EnUS,
    EnGB,
    De,
    Fr,
    Es,
    It,
    Ja,
    ZhCN,
    ZhTW,
    Ko,
    Ru,
    Pt,
    PtBR,
}

impl LanguageCode {
    pub fn as_str(&self) -> &'static str {
        match self {
            LanguageCode::EnUS => "en-US",
            LanguageCode::EnGB => "en-GB",
            LanguageCode::De => "de",
            LanguageCode::Fr => "fr",
            LanguageCode::Es => "es",
            LanguageCode::It => "it",
            LanguageCode::Ja => "ja",
            LanguageCode::ZhCN => "zh-CN",
            LanguageCode::ZhTW => "zh-TW",
            LanguageCode::Ko => "ko",
            LanguageCode::Ru => "ru",
            LanguageCode::Pt => "pt",
            LanguageCode::PtBR => "pt-BR",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "en-US" => Some(LanguageCode::EnUS),
            "en-GB" => Some(LanguageCode::EnGB),
            "de" => Some(LanguageCode::De),
            "fr" => Some(LanguageCode::Fr),
            "es" => Some(LanguageCode::Es),
            "it" => Some(LanguageCode::It),
            "ja" => Some(LanguageCode::Ja),
            "zh-CN" => Some(LanguageCode::ZhCN),
            "zh-TW" => Some(LanguageCode::ZhTW),
            "ko" => Some(LanguageCode::Ko),
            "ru" => Some(LanguageCode::Ru),
            "pt" => Some(LanguageCode::Pt),
            "pt-BR" => Some(LanguageCode::PtBR),
            _ => None,
        }
    }
}

/// Plural form rules for different languages
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluralForm {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

/// Pluralization rules for each language
pub trait PluralRules {
    fn get_plural_form(&self, n: u32) -> PluralForm;
}

pub struct EnglishPlurals;
impl PluralRules for EnglishPlurals {
    fn get_plural_form(&self, n: u32) -> PluralForm {
        if n == 1 {
            PluralForm::One
        } else {
            PluralForm::Other
        }
    }
}

pub struct FrenchPlurals;
impl PluralRules for FrenchPlurals {
    fn get_plural_form(&self, n: u32) -> PluralForm {
        if n == 0 || n == 1 {
            PluralForm::One
        } else {
            PluralForm::Other
        }
    }
}

pub struct RussianPlurals;
impl PluralRules for RussianPlurals {
    fn get_plural_form(&self, n: u32) -> PluralForm {
        let mod10 = n % 10;
        let mod100 = n % 100;

        if mod10 == 1 && mod100 != 11 {
            PluralForm::One
        } else if mod10 >= 2 && mod10 <= 4 && (mod100 < 10 || mod100 >= 20) {
            PluralForm::Few
        } else {
            PluralForm::Other
        }
    }
}

pub struct JapanesePlurals;
impl PluralRules for JapanesePlurals {
    fn get_plural_form(&self, _n: u32) -> PluralForm {
        PluralForm::Other
    }
}

/// Translation key-value store
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationCatalog {
    language: LanguageCode,
    strings: HashMap<String, String>,
    plurals: HashMap<String, HashMap<String, String>>,
}

impl TranslationCatalog {
    /// Create a new translation catalog for the given language
    pub fn new(language: LanguageCode) -> Self {
        TranslationCatalog {
            language,
            strings: HashMap::new(),
            plurals: HashMap::new(),
        }
    }

    /// Add a simple string translation
    pub fn add_string(&mut self, key: &str, value: &str) {
        self.strings.insert(key.to_string(), value.to_string());
    }

    /// Get a simple string translation
    pub fn get_string(&self, key: &str) -> Option<String> {
        self.strings.get(key).cloned()
    }

    /// Add a pluralized translation
    pub fn add_plural(&mut self, key: &str, form: &str, value: &str) {
        self.plurals
            .entry(key.to_string())
            .or_insert_with(HashMap::new)
            .insert(form.to_string(), value.to_string());
    }

    /// Get a pluralized translation based on count
    pub fn get_plural(&self, key: &str, count: u32) -> Option<String> {
        let forms = self.plurals.get(key)?;
        let plural_form = self.get_plural_form(count);
        let form_str = match plural_form {
            PluralForm::Zero => "zero",
            PluralForm::One => "one",
            PluralForm::Two => "two",
            PluralForm::Few => "few",
            PluralForm::Many => "many",
            PluralForm::Other => "other",
        };

        forms.get(form_str).cloned()
    }

    fn get_plural_form(&self, n: u32) -> PluralForm {
        match self.language {
            LanguageCode::EnUS | LanguageCode::EnGB => EnglishPlurals.get_plural_form(n),
            LanguageCode::Fr => FrenchPlurals.get_plural_form(n),
            LanguageCode::Ru => RussianPlurals.get_plural_form(n),
            LanguageCode::Ja | LanguageCode::ZhCN | LanguageCode::ZhTW | LanguageCode::Ko => {
                JapanesePlurals.get_plural_form(n)
            }
            _ => EnglishPlurals.get_plural_form(n),
        }
    }

    pub fn language(&self) -> LanguageCode {
        self.language
    }

    pub fn string_count(&self) -> usize {
        self.strings.len()
    }

    pub fn plural_count(&self) -> usize {
        self.plurals.len()
    }
}

/// Global translation manager
pub struct TranslationManager {
    catalogs: HashMap<LanguageCode, TranslationCatalog>,
    current_language: LanguageCode,
}

impl TranslationManager {
    /// Create a new translation manager with English as default
    pub fn new() -> Self {
        TranslationManager {
            catalogs: HashMap::new(),
            current_language: LanguageCode::EnUS,
        }
    }

    /// Register a translation catalog
    pub fn register_catalog(&mut self, catalog: TranslationCatalog) {
        self.catalogs.insert(catalog.language(), catalog);
    }

    /// Set the current active language
    pub fn set_language(&mut self, language: LanguageCode) -> bool {
        if self.catalogs.contains_key(&language) {
            self.current_language = language;
            true
        } else {
            false
        }
    }

    /// Get the current active language
    pub fn current_language(&self) -> LanguageCode {
        self.current_language
    }

    /// Translate a key using the current language
    pub fn translate(&self, key: &str) -> Option<String> {
        self.catalogs
            .get(&self.current_language)
            .and_then(|cat| cat.get_string(key))
    }

    /// Translate a pluralized key
    pub fn translate_plural(&self, key: &str, count: u32) -> Option<String> {
        self.catalogs
            .get(&self.current_language)
            .and_then(|cat| cat.get_plural(key, count))
    }

    /// Get all available languages
    pub fn available_languages(&self) -> Vec<LanguageCode> {
        self.catalogs.keys().copied().collect()
    }
}

impl Default for TranslationManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_language_code_as_str() {
        assert_eq!(LanguageCode::EnUS.as_str(), "en-US");
        assert_eq!(LanguageCode::De.as_str(), "de");
        assert_eq!(LanguageCode::Ja.as_str(), "ja");
    }

    #[test]
    fn test_language_code_from_str() {
        assert_eq!(LanguageCode::from_str("en-US"), Some(LanguageCode::EnUS));
        assert_eq!(LanguageCode::from_str("de"), Some(LanguageCode::De));
        assert_eq!(LanguageCode::from_str("unknown"), None);
    }

    #[test]
    fn test_english_plural_rules() {
        let rules = EnglishPlurals;
        assert_eq!(rules.get_plural_form(1), PluralForm::One);
        assert_eq!(rules.get_plural_form(0), PluralForm::Other);
        assert_eq!(rules.get_plural_form(2), PluralForm::Other);
        assert_eq!(rules.get_plural_form(100), PluralForm::Other);
    }

    #[test]
    fn test_french_plural_rules() {
        let rules = FrenchPlurals;
        assert_eq!(rules.get_plural_form(0), PluralForm::One);
        assert_eq!(rules.get_plural_form(1), PluralForm::One);
        assert_eq!(rules.get_plural_form(2), PluralForm::Other);
        assert_eq!(rules.get_plural_form(100), PluralForm::Other);
    }

    #[test]
    fn test_russian_plural_rules() {
        let rules = RussianPlurals;
        assert_eq!(rules.get_plural_form(1), PluralForm::One);
        assert_eq!(rules.get_plural_form(21), PluralForm::One);
        assert_eq!(rules.get_plural_form(2), PluralForm::Few);
        assert_eq!(rules.get_plural_form(5), PluralForm::Other);
        assert_eq!(rules.get_plural_form(0), PluralForm::Other);
    }

    #[test]
    fn test_japanese_plural_rules() {
        let rules = JapanesePlurals;
        assert_eq!(rules.get_plural_form(0), PluralForm::Other);
        assert_eq!(rules.get_plural_form(100), PluralForm::Other);
    }

    #[test]
    fn test_translation_catalog_creation() {
        let catalog = TranslationCatalog::new(LanguageCode::EnUS);
        assert_eq!(catalog.language(), LanguageCode::EnUS);
        assert_eq!(catalog.string_count(), 0);
        assert_eq!(catalog.plural_count(), 0);
    }

    #[test]
    fn test_add_and_get_string() {
        let mut catalog = TranslationCatalog::new(LanguageCode::EnUS);
        catalog.add_string("hello", "Hello");
        catalog.add_string("goodbye", "Goodbye");
        assert_eq!(catalog.get_string("hello"), Some("Hello".to_string()));
        assert_eq!(catalog.get_string("goodbye"), Some("Goodbye".to_string()));
        assert_eq!(catalog.get_string("missing"), None);
    }

    #[test]
    fn test_add_and_get_plural() {
        let mut catalog = TranslationCatalog::new(LanguageCode::EnUS);
        catalog.add_plural("apples", "one", "1 apple");
        catalog.add_plural("apples", "other", "{count} apples");

        assert_eq!(catalog.get_plural("apples", 1), Some("1 apple".to_string()));
        assert_eq!(catalog.get_plural("apples", 2), Some("{count} apples".to_string()));
    }

    #[test]
    fn test_plural_with_different_languages() {
        let mut en_cat = TranslationCatalog::new(LanguageCode::EnUS);
        en_cat.add_plural("item", "one", "one item");
        en_cat.add_plural("item", "other", "many items");

        let mut fr_cat = TranslationCatalog::new(LanguageCode::Fr);
        fr_cat.add_plural("item", "one", "un article");
        fr_cat.add_plural("item", "other", "plusieurs articles");

        assert_eq!(en_cat.get_plural("item", 1), Some("one item".to_string()));
        assert_eq!(fr_cat.get_plural("item", 0), Some("un article".to_string()));
    }

    #[test]
    fn test_translation_manager_creation() {
        let manager = TranslationManager::new();
        assert_eq!(manager.current_language(), LanguageCode::EnUS);
    }

    #[test]
    fn test_register_and_set_language() {
        let mut manager = TranslationManager::new();
        let en_catalog = TranslationCatalog::new(LanguageCode::EnUS);
        manager.register_catalog(en_catalog);

        assert_eq!(manager.set_language(LanguageCode::EnUS), true);
        assert_eq!(manager.set_language(LanguageCode::De), false);
    }

    #[test]
    fn test_translate_string() {
        let mut manager = TranslationManager::new();
        let mut en_catalog = TranslationCatalog::new(LanguageCode::EnUS);
        en_catalog.add_string("greeting", "Hello");
        manager.register_catalog(en_catalog);
        manager.set_language(LanguageCode::EnUS);

        assert_eq!(manager.translate("greeting"), Some("Hello".to_string()));
        assert_eq!(manager.translate("missing"), None);
    }

    #[test]
    fn test_translate_plural() {
        let mut manager = TranslationManager::new();
        let mut en_catalog = TranslationCatalog::new(LanguageCode::EnUS);
        en_catalog.add_plural("files", "one", "1 file");
        en_catalog.add_plural("files", "other", "{count} files");
        manager.register_catalog(en_catalog);
        manager.set_language(LanguageCode::EnUS);

        assert_eq!(manager.translate_plural("files", 1), Some("1 file".to_string()));
        assert_eq!(manager.translate_plural("files", 5), Some("{count} files".to_string()));
    }

    #[test]
    fn test_multiple_languages() {
        let mut manager = TranslationManager::new();

        let mut en_catalog = TranslationCatalog::new(LanguageCode::EnUS);
        en_catalog.add_string("hello", "Hello");
        manager.register_catalog(en_catalog);

        let mut de_catalog = TranslationCatalog::new(LanguageCode::De);
        de_catalog.add_string("hello", "Hallo");
        manager.register_catalog(de_catalog);

        manager.set_language(LanguageCode::EnUS);
        assert_eq!(manager.translate("hello"), Some("Hello".to_string()));

        manager.set_language(LanguageCode::De);
        assert_eq!(manager.translate("hello"), Some("Hallo".to_string()));
    }

    #[test]
    fn test_available_languages() {
        let mut manager = TranslationManager::new();
        manager.register_catalog(TranslationCatalog::new(LanguageCode::EnUS));
        manager.register_catalog(TranslationCatalog::new(LanguageCode::De));
        manager.register_catalog(TranslationCatalog::new(LanguageCode::Fr));

        let languages = manager.available_languages();
        assert_eq!(languages.len(), 3);
        assert!(languages.contains(&LanguageCode::EnUS));
        assert!(languages.contains(&LanguageCode::De));
        assert!(languages.contains(&LanguageCode::Fr));
    }

    #[test]
    fn test_language_code_roundtrip() {
        for lang in [
            LanguageCode::EnUS,
            LanguageCode::De,
            LanguageCode::Ja,
            LanguageCode::ZhCN,
        ] {
            let str_repr = lang.as_str();
            assert_eq!(LanguageCode::from_str(str_repr), Some(lang));
        }
    }
}
