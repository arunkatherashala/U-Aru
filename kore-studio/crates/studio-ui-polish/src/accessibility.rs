//! Accessibility features for KORE Studio UI

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ContrastLevel {
    AA,    // Minimum 4.5:1
    AAA,   // Minimum 7:1
}

impl ContrastLevel {
    pub fn min_ratio(&self) -> f32 {
        match self {
            ContrastLevel::AA => 4.5,
            ContrastLevel::AAA => 7.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ColorBlindMode {
    pub name: String,
    pub filter_id: String,
}

impl ColorBlindMode {
    pub fn new(name: &str, filter_id: &str) -> Self {
        ColorBlindMode {
            name: name.to_string(),
            filter_id: filter_id.to_string(),
        }
    }

    pub fn protanopia() -> Self {
        ColorBlindMode::new("Protanopia", "protanopia")
    }

    pub fn deuteranopia() -> Self {
        ColorBlindMode::new("Deuteranopia", "deuteranopia")
    }

    pub fn tritanopia() -> Self {
        ColorBlindMode::new("Tritanopia", "tritanopia")
    }

    pub fn achromatomalopia() -> Self {
        ColorBlindMode::new("Achromatomalopia", "achromatomalopia")
    }
}

#[derive(Debug, Clone)]
pub struct AccessibilitySettings {
    pub high_contrast: bool,
    pub reduce_motion: bool,
    pub large_text: bool,
    pub color_blind_mode: Option<ColorBlindMode>,
    pub screen_reader_enabled: bool,
    pub focus_indicators: bool,
    pub keyboard_navigation: bool,
}

impl AccessibilitySettings {
    pub fn new() -> Self {
        AccessibilitySettings {
            high_contrast: false,
            reduce_motion: false,
            large_text: false,
            color_blind_mode: None,
            screen_reader_enabled: false,
            focus_indicators: true,
            keyboard_navigation: true,
        }
    }

    pub fn with_high_contrast(mut self, enabled: bool) -> Self {
        self.high_contrast = enabled;
        self
    }

    pub fn with_reduce_motion(mut self, enabled: bool) -> Self {
        self.reduce_motion = enabled;
        self
    }

    pub fn with_large_text(mut self, enabled: bool) -> Self {
        self.large_text = enabled;
        self
    }

    pub fn with_color_blind_mode(mut self, mode: Option<ColorBlindMode>) -> Self {
        self.color_blind_mode = mode;
        self
    }

    pub fn with_screen_reader(mut self, enabled: bool) -> Self {
        self.screen_reader_enabled = enabled;
        self
    }

    pub fn get_text_scale(&self) -> f32 {
        if self.large_text {
            1.5
        } else {
            1.0
        }
    }

    pub fn get_animation_speed(&self) -> f32 {
        if self.reduce_motion {
            0.5
        } else {
            1.0
        }
    }

    pub fn has_any_enabled(&self) -> bool {
        self.high_contrast
            || self.reduce_motion
            || self.large_text
            || self.color_blind_mode.is_some()
            || self.screen_reader_enabled
    }
}

impl Default for AccessibilitySettings {
    fn default() -> Self {
        Self::new()
    }
}

pub struct ContrastChecker;

impl ContrastChecker {
    pub fn calculate_luminance(r: u8, g: u8, b: u8) -> f32 {
        let r = (r as f32) / 255.0;
        let g = (g as f32) / 255.0;
        let b = (b as f32) / 255.0;

        let r = if r <= 0.03928 {
            r / 12.92
        } else {
            ((r + 0.055) / 1.055).powf(2.4)
        };
        let g = if g <= 0.03928 {
            g / 12.92
        } else {
            ((g + 0.055) / 1.055).powf(2.4)
        };
        let b = if b <= 0.03928 {
            b / 12.92
        } else {
            ((b + 0.055) / 1.055).powf(2.4)
        };

        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn calculate_contrast(
        r1: u8,
        g1: u8,
        b1: u8,
        r2: u8,
        g2: u8,
        b2: u8,
    ) -> f32 {
        let l1 = Self::calculate_luminance(r1, g1, b1);
        let l2 = Self::calculate_luminance(r2, g2, b2);

        let lighter = l1.max(l2);
        let darker = l1.min(l2);

        (lighter + 0.05) / (darker + 0.05)
    }

    pub fn meets_level(
        r1: u8,
        g1: u8,
        b1: u8,
        r2: u8,
        g2: u8,
        b2: u8,
        level: ContrastLevel,
    ) -> bool {
        let ratio = Self::calculate_contrast(r1, g1, b1, r2, g2, b2);
        ratio >= level.min_ratio()
    }
}

pub struct AccessibilityValidator {
    rules: HashMap<String, bool>,
}

impl AccessibilityValidator {
    pub fn new() -> Self {
        AccessibilityValidator {
            rules: HashMap::new(),
        }
    }

    pub fn add_rule(&mut self, name: &str, satisfied: bool) {
        self.rules.insert(name.to_string(), satisfied);
    }

    pub fn validate_all(&self) -> bool {
        self.rules.values().all(|&val| val)
    }

    pub fn get_violations(&self) -> Vec<String> {
        self.rules
            .iter()
            .filter(|(_, &satisfied)| !satisfied)
            .map(|(name, _)| name.clone())
            .collect()
    }

    pub fn violation_count(&self) -> usize {
        self.get_violations().len()
    }
}

impl Default for AccessibilityValidator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_contrast_level_aa() {
        assert_eq!(ContrastLevel::AA.min_ratio(), 4.5);
    }

    #[test]
    fn test_contrast_level_aaa() {
        assert_eq!(ContrastLevel::AAA.min_ratio(), 7.0);
    }

    #[test]
    fn test_color_blind_mode_protanopia() {
        let mode = ColorBlindMode::protanopia();
        assert_eq!(mode.name, "Protanopia");
        assert_eq!(mode.filter_id, "protanopia");
    }

    #[test]
    fn test_color_blind_mode_deuteranopia() {
        let mode = ColorBlindMode::deuteranopia();
        assert_eq!(mode.name, "Deuteranopia");
    }

    #[test]
    fn test_color_blind_mode_tritanopia() {
        let mode = ColorBlindMode::tritanopia();
        assert_eq!(mode.name, "Tritanopia");
    }

    #[test]
    fn test_color_blind_mode_achromatomalopia() {
        let mode = ColorBlindMode::achromatomalopia();
        assert_eq!(mode.name, "Achromatomalopia");
    }

    #[test]
    fn test_color_blind_mode_creation() {
        let mode = ColorBlindMode::new("Custom", "custom-filter");
        assert_eq!(mode.name, "Custom");
        assert_eq!(mode.filter_id, "custom-filter");
    }

    #[test]
    fn test_accessibility_settings_default() {
        let settings = AccessibilitySettings::new();
        assert!(!settings.high_contrast);
        assert!(!settings.reduce_motion);
        assert!(!settings.large_text);
        assert!(settings.focus_indicators);
        assert!(settings.keyboard_navigation);
    }

    #[test]
    fn test_accessibility_settings_with_high_contrast() {
        let settings = AccessibilitySettings::new().with_high_contrast(true);
        assert!(settings.high_contrast);
    }

    #[test]
    fn test_accessibility_settings_with_reduce_motion() {
        let settings = AccessibilitySettings::new().with_reduce_motion(true);
        assert!(settings.reduce_motion);
    }

    #[test]
    fn test_accessibility_settings_with_large_text() {
        let settings = AccessibilitySettings::new().with_large_text(true);
        assert!(settings.large_text);
    }

    #[test]
    fn test_accessibility_settings_with_color_blind_mode() {
        let mode = ColorBlindMode::protanopia();
        let settings = AccessibilitySettings::new().with_color_blind_mode(Some(mode.clone()));
        assert!(settings.color_blind_mode.is_some());
        assert_eq!(settings.color_blind_mode.unwrap().name, "Protanopia");
    }

    #[test]
    fn test_accessibility_settings_with_screen_reader() {
        let settings = AccessibilitySettings::new().with_screen_reader(true);
        assert!(settings.screen_reader_enabled);
    }

    #[test]
    fn test_accessibility_settings_get_text_scale_normal() {
        let settings = AccessibilitySettings::new();
        assert_eq!(settings.get_text_scale(), 1.0);
    }

    #[test]
    fn test_accessibility_settings_get_text_scale_large() {
        let settings = AccessibilitySettings::new().with_large_text(true);
        assert_eq!(settings.get_text_scale(), 1.5);
    }

    #[test]
    fn test_accessibility_settings_get_animation_speed_normal() {
        let settings = AccessibilitySettings::new();
        assert_eq!(settings.get_animation_speed(), 1.0);
    }

    #[test]
    fn test_accessibility_settings_get_animation_speed_reduced() {
        let settings = AccessibilitySettings::new().with_reduce_motion(true);
        assert_eq!(settings.get_animation_speed(), 0.5);
    }

    #[test]
    fn test_accessibility_settings_has_any_enabled_false() {
        let settings = AccessibilitySettings::new();
        assert!(!settings.has_any_enabled());
    }

    #[test]
    fn test_accessibility_settings_has_any_enabled_true() {
        let settings = AccessibilitySettings::new().with_large_text(true);
        assert!(settings.has_any_enabled());
    }

    #[test]
    fn test_accessibility_settings_chaining() {
        let settings = AccessibilitySettings::new()
            .with_high_contrast(true)
            .with_reduce_motion(true)
            .with_large_text(true);

        assert!(settings.high_contrast);
        assert!(settings.reduce_motion);
        assert!(settings.large_text);
    }

    #[test]
    fn test_contrast_checker_white_black() {
        let ratio = ContrastChecker::calculate_contrast(255, 255, 255, 0, 0, 0);
        assert!(ratio > 20.0); // White on black should have very high contrast
    }

    #[test]
    fn test_contrast_checker_same_color() {
        let ratio = ContrastChecker::calculate_contrast(100, 100, 100, 100, 100, 100);
        assert!(ratio < 1.1); // Same color should have ratio near 1.0
    }

    #[test]
    fn test_contrast_checker_luminance_white() {
        let lum = ContrastChecker::calculate_luminance(255, 255, 255);
        assert_eq!(lum, 1.0);
    }

    #[test]
    fn test_contrast_checker_luminance_black() {
        let lum = ContrastChecker::calculate_luminance(0, 0, 0);
        assert_eq!(lum, 0.0);
    }

    #[test]
    fn test_contrast_checker_meets_level_aa() {
        let meets = ContrastChecker::meets_level(255, 255, 255, 0, 0, 0, ContrastLevel::AA);
        assert!(meets);
    }

    #[test]
    fn test_contrast_checker_meets_level_aaa() {
        let meets = ContrastChecker::meets_level(255, 255, 255, 0, 0, 0, ContrastLevel::AAA);
        assert!(meets);
    }

    #[test]
    fn test_contrast_checker_fails_low_contrast() {
        let meets = ContrastChecker::meets_level(200, 200, 200, 210, 210, 210, ContrastLevel::AA);
        assert!(!meets);
    }

    #[test]
    fn test_accessibility_validator_creation() {
        let validator = AccessibilityValidator::new();
        assert_eq!(validator.violation_count(), 0);
    }

    #[test]
    fn test_accessibility_validator_add_rule() {
        let mut validator = AccessibilityValidator::new();
        validator.add_rule("contrast", true);
        assert_eq!(validator.violation_count(), 0);
    }

    #[test]
    fn test_accessibility_validator_add_violation() {
        let mut validator = AccessibilityValidator::new();
        validator.add_rule("contrast", false);
        assert_eq!(validator.violation_count(), 1);
    }

    #[test]
    fn test_accessibility_validator_validate_all_pass() {
        let mut validator = AccessibilityValidator::new();
        validator.add_rule("contrast", true);
        validator.add_rule("focus", true);
        assert!(validator.validate_all());
    }

    #[test]
    fn test_accessibility_validator_validate_all_fail() {
        let mut validator = AccessibilityValidator::new();
        validator.add_rule("contrast", true);
        validator.add_rule("focus", false);
        assert!(!validator.validate_all());
    }

    #[test]
    fn test_accessibility_validator_get_violations() {
        let mut validator = AccessibilityValidator::new();
        validator.add_rule("contrast", false);
        validator.add_rule("focus", false);
        validator.add_rule("keyboard", true);
        let violations = validator.get_violations();
        assert_eq!(violations.len(), 2);
    }

    #[test]
    fn test_accessibility_settings_default_trait() {
        let settings = AccessibilitySettings::default();
        assert!(!settings.high_contrast);
    }

    #[test]
    fn test_accessibility_validator_default() {
        let validator = AccessibilityValidator::default();
        assert!(validator.validate_all());
    }

    #[test]
    fn test_color_blind_mode_clone() {
        let mode1 = ColorBlindMode::protanopia();
        let mode2 = mode1.clone();
        assert_eq!(mode1.name, mode2.name);
    }

    #[test]
    fn test_accessibility_settings_clone() {
        let settings1 = AccessibilitySettings::new().with_large_text(true);
        let settings2 = settings1.clone();
        assert_eq!(settings1.large_text, settings2.large_text);
    }

    #[test]
    fn test_contrast_checker_symmetry() {
        let ratio1 = ContrastChecker::calculate_contrast(100, 150, 200, 50, 75, 100);
        let ratio2 = ContrastChecker::calculate_contrast(50, 75, 100, 100, 150, 200);
        assert_eq!(ratio1, ratio2);
    }

    #[test]
    fn test_contrast_level_aa_higher_than_aaa() {
        assert!(ContrastLevel::AAA.min_ratio() > ContrastLevel::AA.min_ratio());
    }
}
