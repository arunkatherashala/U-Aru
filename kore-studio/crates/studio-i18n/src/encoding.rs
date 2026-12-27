//! Character encoding and text processing utilities for localization

use crate::translation::LanguageCode;
use serde::{Deserialize, Serialize};

/// Supported character encodings
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Encoding {
    UTF8,
    UTF16LE,
    UTF16BE,
    ASCII,
    ISO88591,
    Windows1252,
}

impl Encoding {
    pub fn as_str(&self) -> &'static str {
        match self {
            Encoding::UTF8 => "UTF-8",
            Encoding::UTF16LE => "UTF-16LE",
            Encoding::UTF16BE => "UTF-16BE",
            Encoding::ASCII => "ASCII",
            Encoding::ISO88591 => "ISO-8859-1",
            Encoding::Windows1252 => "Windows-1252",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "UTF-8" | "utf-8" => Some(Encoding::UTF8),
            "UTF-16LE" | "utf-16le" => Some(Encoding::UTF16LE),
            "UTF-16BE" | "utf-16be" => Some(Encoding::UTF16BE),
            "ASCII" | "ascii" => Some(Encoding::ASCII),
            "ISO-8859-1" | "iso-8859-1" => Some(Encoding::ISO88591),
            "Windows-1252" | "windows-1252" => Some(Encoding::Windows1252),
            _ => None,
        }
    }

    pub fn recommended_for_language(language: LanguageCode) -> Self {
        match language {
            LanguageCode::Ja | LanguageCode::ZhCN | LanguageCode::ZhTW | LanguageCode::Ko => {
                Encoding::UTF8
            }
            LanguageCode::Ru => Encoding::UTF8,
            _ => Encoding::UTF8,
        }
    }
}

/// Text normalizer for different character representations
pub struct TextNormalizer;

impl TextNormalizer {
    /// Convert text to NFC (Canonical Decomposition, followed by Canonical Composition)
    pub fn normalize_nfc(text: &str) -> String {
        // For now, return as-is; in production, use unicode-normalization crate
        text.to_string()
    }

    /// Convert text to NFD (Canonical Decomposition)
    pub fn normalize_nfd(text: &str) -> String {
        // For now, return as-is; in production, use unicode-normalization crate
        text.to_string()
    }

    /// Remove diacritical marks (accents)
    pub fn remove_accents(text: &str) -> String {
        let replacements = [
            ('à', 'a'),
            ('á', 'a'),
            ('â', 'a'),
            ('ã', 'a'),
            ('ä', 'a'),
            ('å', 'a'),
            ('è', 'e'),
            ('é', 'e'),
            ('ê', 'e'),
            ('ë', 'e'),
            ('ì', 'i'),
            ('í', 'i'),
            ('î', 'i'),
            ('ï', 'i'),
            ('ò', 'o'),
            ('ó', 'o'),
            ('ô', 'o'),
            ('õ', 'o'),
            ('ö', 'o'),
            ('ù', 'u'),
            ('ú', 'u'),
            ('û', 'u'),
            ('ü', 'u'),
            ('ç', 'c'),
            ('ñ', 'n'),
        ];

        let mut result = String::new();
        for ch in text.chars() {
            let replacement = replacements.iter().find(|&&(from, _)| from == ch);
            if let Some(&(_, to)) = replacement {
                result.push(to);
            } else {
                result.push(ch);
            }
        }
        result
    }

    /// Check if text is valid UTF-8
    pub fn is_valid_utf8(bytes: &[u8]) -> bool {
        std::str::from_utf8(bytes).is_ok()
    }

    /// Count grapheme clusters (user-visible characters)
    pub fn grapheme_count(text: &str) -> usize {
        // Simplified: for production, use unicode-segmentation crate
        text.chars().count()
    }

    /// Determine text directionality (LTR or RTL)
    pub fn detect_direction(text: &str) -> TextDirection {
        // Simple heuristic: check for RTL Unicode ranges
        for ch in text.chars() {
            match ch as u32 {
                // Hebrew
                0x0590..=0x05FF => return TextDirection::RTL,
                // Arabic
                0x0600..=0x06FF => return TextDirection::RTL,
                // Syriac
                0x0700..=0x074F => return TextDirection::RTL,
                // Thaana
                0x0780..=0x07BF => return TextDirection::RTL,
                // NKo
                0x07C0..=0x07FF => return TextDirection::RTL,
                // Latin
                0x0041..=0x005A | 0x0061..=0x007A => return TextDirection::LTR,
                _ => {}
            }
        }
        TextDirection::LTR
    }

    /// Count words in text
    pub fn word_count(text: &str) -> usize {
        text.split_whitespace().count()
    }

    /// Count lines in text
    pub fn line_count(text: &str) -> usize {
        if text.is_empty() {
            0
        } else {
            text.lines().count().max(1)
        }
    }

    /// Uppercase text respecting language rules
    pub fn to_uppercase_locale(text: &str, _language: LanguageCode) -> String {
        // Simplified; in production, use case folding rules per language
        text.to_uppercase()
    }

    /// Lowercase text respecting language rules
    pub fn to_lowercase_locale(text: &str, _language: LanguageCode) -> String {
        // Simplified; in production, use case folding rules per language
        text.to_lowercase()
    }

    /// Title case respecting language rules
    pub fn to_titlecase_locale(text: &str, _language: LanguageCode) -> String {
        let mut result = String::new();
        let mut start_of_word = true;

        for ch in text.chars() {
            if ch.is_whitespace() || ch == '-' {
                result.push(ch);
                start_of_word = true;
            } else if start_of_word {
                result.push(ch.to_uppercase().to_string().chars().next().unwrap_or(ch));
                start_of_word = false;
            } else {
                result.push(ch);
            }
        }

        result
    }

    /// Strip whitespace from both ends
    pub fn trim(text: &str) -> &str {
        text.trim()
    }

    /// Reverse a string (useful for RTL languages)
    pub fn reverse_string(text: &str) -> String {
        text.chars().rev().collect()
    }

    /// Split text into lines while respecting encoding
    pub fn split_lines(text: &str) -> Vec<&str> {
        text.lines().collect()
    }
}

/// Text directionality
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextDirection {
    LTR,
    RTL,
}

/// Locale-specific string validator
pub struct StringValidator;

impl StringValidator {
    /// Check if string is empty or whitespace-only
    pub fn is_empty_or_whitespace(text: &str) -> bool {
        text.trim().is_empty()
    }

    /// Validate email address (simple check)
    pub fn is_valid_email(email: &str) -> bool {
        email.contains('@') && email.contains('.')
    }

    /// Validate URL format (simple check)
    pub fn is_valid_url(url: &str) -> bool {
        url.starts_with("http://") || url.starts_with("https://") || url.starts_with("file://")
    }

    /// Check if string contains only ASCII characters
    pub fn is_ascii_only(text: &str) -> bool {
        text.chars().all(|ch| ch.is_ascii())
    }

    /// Check if string contains only digits
    pub fn is_numeric(text: &str) -> bool {
        !text.is_empty() && text.chars().all(|ch| ch.is_ascii_digit())
    }

    /// Check if string contains only alphanumeric characters
    pub fn is_alphanumeric(text: &str) -> bool {
        !text.is_empty() && text.chars().all(|ch| ch.is_alphanumeric())
    }

    /// Maximum recommended line length for different languages (in characters)
    pub fn recommended_line_length(language: LanguageCode) -> usize {
        match language {
            LanguageCode::Ja | LanguageCode::ZhCN | LanguageCode::ZhTW => 40,
            LanguageCode::Ru | LanguageCode::De => 60,
            _ => 80,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encoding_as_str() {
        assert_eq!(Encoding::UTF8.as_str(), "UTF-8");
        assert_eq!(Encoding::UTF16LE.as_str(), "UTF-16LE");
        assert_eq!(Encoding::ASCII.as_str(), "ASCII");
    }

    #[test]
    fn test_encoding_from_str() {
        assert_eq!(Encoding::from_str("UTF-8"), Some(Encoding::UTF8));
        assert_eq!(Encoding::from_str("utf-8"), Some(Encoding::UTF8));
        assert_eq!(Encoding::from_str("ASCII"), Some(Encoding::ASCII));
        assert_eq!(Encoding::from_str("unknown"), None);
    }

    #[test]
    fn test_recommended_encoding_for_languages() {
        assert_eq!(
            Encoding::recommended_for_language(LanguageCode::Ja),
            Encoding::UTF8
        );
        assert_eq!(
            Encoding::recommended_for_language(LanguageCode::EnUS),
            Encoding::UTF8
        );
    }

    #[test]
    fn test_remove_accents() {
        assert_eq!(TextNormalizer::remove_accents("café"), "cafe");
        assert_eq!(TextNormalizer::remove_accents("naïve"), "naive");
        assert_eq!(TextNormalizer::remove_accents("señor"), "senor");
    }

    #[test]
    fn test_is_valid_utf8() {
        assert!(TextNormalizer::is_valid_utf8("Hello".as_bytes()));
        assert!(TextNormalizer::is_valid_utf8("café".as_bytes()));
        assert!(TextNormalizer::is_valid_utf8("你好".as_bytes()));
    }

    #[test]
    fn test_grapheme_count() {
        assert_eq!(TextNormalizer::grapheme_count("hello"), 5);
        assert_eq!(TextNormalizer::grapheme_count("café"), 4);
        assert_eq!(TextNormalizer::grapheme_count(""), 0);
    }

    #[test]
    fn test_detect_direction_ltr() {
        let direction = TextNormalizer::detect_direction("Hello World");
        assert_eq!(direction, TextDirection::LTR);
    }

    #[test]
    fn test_word_count() {
        assert_eq!(TextNormalizer::word_count("hello world"), 2);
        assert_eq!(TextNormalizer::word_count("one"), 1);
        assert_eq!(TextNormalizer::word_count(""), 0);
    }

    #[test]
    fn test_line_count() {
        assert_eq!(TextNormalizer::line_count("line1\nline2"), 2);
        assert_eq!(TextNormalizer::line_count("single"), 1);
        assert_eq!(TextNormalizer::line_count(""), 1);
    }

    #[test]
    fn test_to_uppercase_locale() {
        assert_eq!(
            TextNormalizer::to_uppercase_locale("hello", LanguageCode::EnUS),
            "HELLO"
        );
    }

    #[test]
    fn test_to_lowercase_locale() {
        assert_eq!(
            TextNormalizer::to_lowercase_locale("HELLO", LanguageCode::EnUS),
            "hello"
        );
    }

    #[test]
    fn test_to_titlecase_locale() {
        let result = TextNormalizer::to_titlecase_locale("hello world", LanguageCode::EnUS);
        assert!(result.starts_with('H'));
        assert!(result.contains('W'));
    }

    #[test]
    fn test_trim() {
        assert_eq!(TextNormalizer::trim("  hello  "), "hello");
        assert_eq!(TextNormalizer::trim("hello"), "hello");
    }

    #[test]
    fn test_reverse_string() {
        assert_eq!(TextNormalizer::reverse_string("hello"), "olleh");
        assert_eq!(TextNormalizer::reverse_string(""), "");
    }

    #[test]
    fn test_split_lines() {
        let lines = TextNormalizer::split_lines("line1\nline2\nline3");
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "line1");
        assert_eq!(lines[1], "line2");
    }

    #[test]
    fn test_is_empty_or_whitespace() {
        assert!(StringValidator::is_empty_or_whitespace(""));
        assert!(StringValidator::is_empty_or_whitespace("   "));
        assert!(!StringValidator::is_empty_or_whitespace("text"));
    }

    #[test]
    fn test_is_valid_email() {
        assert!(StringValidator::is_valid_email("test@example.com"));
        assert!(!StringValidator::is_valid_email("invalid"));
    }

    #[test]
    fn test_is_valid_url() {
        assert!(StringValidator::is_valid_url("https://example.com"));
        assert!(StringValidator::is_valid_url("http://example.com"));
        assert!(StringValidator::is_valid_url("file:///path"));
        assert!(!StringValidator::is_valid_url("example.com"));
    }

    #[test]
    fn test_is_ascii_only() {
        assert!(StringValidator::is_ascii_only("hello"));
        assert!(!StringValidator::is_ascii_only("café"));
    }

    #[test]
    fn test_is_numeric() {
        assert!(StringValidator::is_numeric("12345"));
        assert!(!StringValidator::is_numeric("123a45"));
        assert!(!StringValidator::is_numeric(""));
    }

    #[test]
    fn test_is_alphanumeric() {
        assert!(StringValidator::is_alphanumeric("hello123"));
        assert!(!StringValidator::is_alphanumeric("hello-123"));
        assert!(!StringValidator::is_alphanumeric(""));
    }

    #[test]
    fn test_recommended_line_length() {
        assert_eq!(StringValidator::recommended_line_length(LanguageCode::Ja), 40);
        assert_eq!(StringValidator::recommended_line_length(LanguageCode::Ru), 60);
        assert_eq!(StringValidator::recommended_line_length(LanguageCode::EnUS), 80);
    }

    #[test]
    fn test_encoding_roundtrip() {
        for enc in [
            Encoding::UTF8,
            Encoding::UTF16LE,
            Encoding::ASCII,
            Encoding::ISO88591,
        ] {
            let str_repr = enc.as_str();
            assert_eq!(Encoding::from_str(str_repr), Some(enc));
        }
    }

    #[test]
    fn test_normalize_nfc() {
        let text = "café";
        let normalized = TextNormalizer::normalize_nfc(text);
        assert_eq!(normalized, text);
    }

    #[test]
    fn test_normalize_nfd() {
        let text = "café";
        let normalized = TextNormalizer::normalize_nfd(text);
        assert_eq!(normalized, text);
    }
}
