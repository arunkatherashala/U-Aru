//! WCAG 2.1 compliance checker for color contrast, font sizes, and text clarity.

use crate::{A11yError, Result};

/// WCAG conformance level
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WcagLevel {
    A,
    AA,
    AAA,
}

/// Result of a color contrast check
#[derive(Debug, Clone, PartialEq)]
pub struct ColorContrastResult {
    pub ratio: f32,
    pub passes_a: bool,
    pub passes_aa: bool,
    pub passes_aaa: bool,
    pub foreground: (u8, u8, u8),
    pub background: (u8, u8, u8),
}

/// WCAG 2.1 compliance checker
pub struct WcagChecker {
    target_level: WcagLevel,
}

impl WcagChecker {
    /// Create a new WCAG checker targeting a specific level
    pub fn new(level: WcagLevel) -> Self {
        Self {
            target_level: level,
        }
    }

    /// Check color contrast between foreground and background colors (RGB format)
    pub fn check_color_contrast(
        fg: (u8, u8, u8),
        bg: (u8, u8, u8),
    ) -> Result<ColorContrastResult> {
        let fg_luminance = Self::relative_luminance(fg)?;
        let bg_luminance = Self::relative_luminance(bg)?;

        let (lighter, darker) = if fg_luminance >= bg_luminance {
            (fg_luminance, bg_luminance)
        } else {
            (bg_luminance, fg_luminance)
        };

        let ratio = (lighter + 0.05) / (darker + 0.05);

        Ok(ColorContrastResult {
            ratio,
            passes_a: ratio >= 3.0,
            passes_aa: ratio >= 4.5,
            passes_aaa: ratio >= 7.0,
            foreground: fg,
            background: bg,
        })
    }

    /// Calculate relative luminance for a color (sRGB color space)
    fn relative_luminance(color: (u8, u8, u8)) -> Result<f32> {
        let r = Self::linearize(color.0);
        let g = Self::linearize(color.1);
        let b = Self::linearize(color.2);

        Ok(0.2126 * r + 0.7152 * g + 0.0722 * b)
    }

    /// Linearize an 8-bit color channel from sRGB
    fn linearize(c: u8) -> f32 {
        let c = c as f32 / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    /// Check if font size meets minimum requirements (in pixels)
    pub fn check_font_size(&self, size: f32, is_bold: bool) -> Result<bool> {
        if size <= 0.0 || size.is_nan() || size.is_infinite() {
            return Err(A11yError::InvalidFontSize(size));
        }

        // Minimum size for normal text: 12px for AA
        // Minimum size for large text: 18px for AA
        let min_size = if is_bold { 14.0 } else { 12.0 };
        Ok(size >= min_size)
    }

    /// Check if text has sufficient contrast
    pub fn check_text_contrast(&self, contrast: f32) -> Result<bool> {
        if contrast < 1.0 || contrast.is_nan() || contrast.is_infinite() {
            return Err(A11yError::InvalidContrast(contrast));
        }

        let required = match self.target_level {
            WcagLevel::A => 3.0,
            WcagLevel::AA => 4.5,
            WcagLevel::AAA => 7.0,
        };

        Ok(contrast >= required)
    }

    /// Verify heading hierarchy (h1 > h2 > h3, etc.)
    pub fn check_heading_hierarchy(heading_levels: &[u8]) -> Result<bool> {
        if heading_levels.is_empty() {
            return Ok(true);
        }

        for (i, &level) in heading_levels.iter().enumerate() {
            if level < 1 || level > 6 {
                return Err(A11yError::Invalid(format!(
                    "invalid heading level: {}",
                    level
                )));
            }

            if i > 0 {
                let prev_level = heading_levels[i - 1];
                // Allow skipping levels up or down, but not more than 1 level jump down
                if level > prev_level + 1 {
                    return Ok(false);
                }
            }
        }

        Ok(true)
    }

    /// Check text spacing requirements (line-height, letter-spacing, etc.)
    pub fn check_text_spacing(
        line_height: f32,
        letter_spacing: f32,
        word_spacing: f32,
        paragraph_spacing: f32,
    ) -> Result<bool> {
        // WCAG 2.1 Success Criterion 1.4.12
        // Line height should be at least 1.5x font size
        if line_height < 1.5 {
            return Ok(false);
        }

        // Letter spacing should be at least 0.12x font size
        if letter_spacing < 0.12 {
            return Ok(false);
        }

        // Word spacing should be at least 0.16x font size
        if word_spacing < 0.16 {
            return Ok(false);
        }

        // Paragraph spacing should be at least 2x font size
        if paragraph_spacing < 2.0 {
            return Ok(false);
        }

        Ok(true)
    }

    /// Check if element has sufficient touch target size (minimum 44x44 pixels)
    pub fn check_touch_target_size(&self, width: f32, height: f32) -> Result<bool> {
        const MIN_TOUCH_TARGET: f32 = 44.0;

        if width <= 0.0 || height <= 0.0 {
            return Err(A11yError::InvalidFontSize(width.min(height)));
        }

        Ok(width >= MIN_TOUCH_TARGET && height >= MIN_TOUCH_TARGET)
    }

    /// Set the target WCAG level
    pub fn set_level(&mut self, level: WcagLevel) {
        self.target_level = level;
    }

    /// Get the current target WCAG level
    pub fn level(&self) -> WcagLevel {
        self.target_level
    }
}

/// Helper function to create an Invalid error
#[allow(dead_code)]
fn invalid<T>(msg: impl Into<String>) -> Result<T> {
    Err(A11yError::Invalid(msg.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wcag_checker_creation() {
        let checker = WcagChecker::new(WcagLevel::AA);
        assert_eq!(checker.level(), WcagLevel::AA);
    }

    #[test]
    fn test_color_contrast_white_black() {
        let result = WcagChecker::check_color_contrast((255, 255, 255), (0, 0, 0))
            .expect("valid colors");
        assert!(result.passes_aaa);
        assert!(result.passes_aa);
        assert!(result.passes_a);
        assert!(result.ratio >= 7.0);
    }

    #[test]
    fn test_color_contrast_light_colors() {
        let result = WcagChecker::check_color_contrast((255, 255, 255), (200, 200, 200))
            .expect("valid colors");
        assert!(!result.passes_a);
        assert!(result.ratio < 3.0);
    }

    #[test]
    fn test_color_contrast_dark_text_on_white() {
        let result = WcagChecker::check_color_contrast((0, 0, 0), (255, 255, 255))
            .expect("valid colors");
        assert!(result.passes_aaa);
    }

    #[test]
    fn test_color_contrast_gray_on_white() {
        let result = WcagChecker::check_color_contrast((128, 128, 128), (255, 255, 255))
            .expect("valid colors");
        assert!(result.passes_a);
        assert!(!result.passes_aa);
    }

    #[test]
    fn test_color_contrast_same_colors() {
        let result = WcagChecker::check_color_contrast((128, 128, 128), (128, 128, 128))
            .expect("valid colors");
        assert_eq!(result.ratio, 1.0);
        assert!(!result.passes_a);
    }

    #[test]
    fn test_relative_luminance_white() {
        let luminance = WcagChecker::relative_luminance((255, 255, 255)).unwrap();
        assert!((luminance - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_relative_luminance_black() {
        let luminance = WcagChecker::relative_luminance((0, 0, 0)).unwrap();
        assert!(luminance < 0.01);
    }

    #[test]
    fn test_relative_luminance_gray() {
        let luminance = WcagChecker::relative_luminance((128, 128, 128)).unwrap();
        assert!(luminance > 0.2 && luminance < 0.3);
    }

    #[test]
    fn test_font_size_valid_normal() {
        let checker = WcagChecker::new(WcagLevel::AA);
        assert!(checker.check_font_size(14.0, false).unwrap());
    }

    #[test]
    fn test_font_size_valid_bold() {
        let checker = WcagChecker::new(WcagLevel::AA);
        assert!(checker.check_font_size(12.0, true).unwrap());
    }

    #[test]
    fn test_font_size_too_small() {
        let checker = WcagChecker::new(WcagLevel::AA);
        assert!(!checker.check_font_size(10.0, false).unwrap());
    }

    #[test]
    fn test_font_size_zero_error() {
        let checker = WcagChecker::new(WcagLevel::AA);
        assert!(checker.check_font_size(0.0, false).is_err());
    }

    #[test]
    fn test_font_size_negative_error() {
        let checker = WcagChecker::new(WcagLevel::AA);
        assert!(checker.check_font_size(-5.0, false).is_err());
    }

    #[test]
    fn test_text_contrast_aa_level() {
        let checker = WcagChecker::new(WcagLevel::AA);
        assert!(checker.check_text_contrast(4.5).unwrap());
        assert!(!checker.check_text_contrast(4.0).unwrap());
    }

    #[test]
    fn test_text_contrast_aaa_level() {
        let checker = WcagChecker::new(WcagLevel::AAA);
        assert!(checker.check_text_contrast(7.0).unwrap());
        assert!(!checker.check_text_contrast(6.5).unwrap());
    }

    #[test]
    fn test_text_contrast_a_level() {
        let checker = WcagChecker::new(WcagLevel::A);
        assert!(checker.check_text_contrast(3.0).unwrap());
        assert!(!checker.check_text_contrast(2.9).unwrap());
    }

    #[test]
    fn test_text_contrast_invalid() {
        let checker = WcagChecker::new(WcagLevel::AA);
        assert!(checker.check_text_contrast(0.5).is_err());
        assert!(checker.check_text_contrast(f32::NAN).is_err());
    }

    #[test]
    fn test_heading_hierarchy_valid() {
        assert!(WcagChecker::check_heading_hierarchy(&[1, 2, 2, 3]).unwrap());
    }

    #[test]
    fn test_heading_hierarchy_skip_levels_up() {
        assert!(WcagChecker::check_heading_hierarchy(&[3, 2, 1]).unwrap());
    }

    #[test]
    fn test_heading_hierarchy_skip_levels_down_invalid() {
        assert!(!WcagChecker::check_heading_hierarchy(&[1, 3, 4]).unwrap());
    }

    #[test]
    fn test_heading_hierarchy_single_level() {
        assert!(WcagChecker::check_heading_hierarchy(&[2]).unwrap());
    }

    #[test]
    fn test_heading_hierarchy_empty() {
        assert!(WcagChecker::check_heading_hierarchy(&[]).unwrap());
    }

    #[test]
    fn test_heading_hierarchy_invalid_level() {
        assert!(WcagChecker::check_heading_hierarchy(&[1, 7]).is_err());
        assert!(WcagChecker::check_heading_hierarchy(&[0, 1]).is_err());
    }

    #[test]
    fn test_text_spacing_valid() {
        assert!(WcagChecker::check_text_spacing(1.5, 0.12, 0.16, 2.0).unwrap());
    }

    #[test]
    fn test_text_spacing_low_line_height() {
        assert!(!WcagChecker::check_text_spacing(1.4, 0.12, 0.16, 2.0).unwrap());
    }

    #[test]
    fn test_text_spacing_low_letter_spacing() {
        assert!(!WcagChecker::check_text_spacing(1.5, 0.11, 0.16, 2.0).unwrap());
    }

    #[test]
    fn test_text_spacing_low_word_spacing() {
        assert!(!WcagChecker::check_text_spacing(1.5, 0.12, 0.15, 2.0).unwrap());
    }

    #[test]
    fn test_text_spacing_low_paragraph_spacing() {
        assert!(!WcagChecker::check_text_spacing(1.5, 0.12, 0.16, 1.9).unwrap());
    }

    #[test]
    fn test_text_spacing_all_valid() {
        assert!(WcagChecker::check_text_spacing(2.0, 0.2, 0.3, 3.0).unwrap());
    }

    #[test]
    fn test_touch_target_size_valid() {
        let checker = WcagChecker::new(WcagLevel::AA);
        assert!(checker.check_touch_target_size(44.0, 44.0).unwrap());
    }

    #[test]
    fn test_touch_target_size_larger() {
        let checker = WcagChecker::new(WcagLevel::AA);
        assert!(checker.check_touch_target_size(100.0, 100.0).unwrap());
    }

    #[test]
    fn test_touch_target_size_too_small() {
        let checker = WcagChecker::new(WcagLevel::AA);
        assert!(!checker.check_touch_target_size(40.0, 40.0).unwrap());
    }

    #[test]
    fn test_touch_target_size_zero() {
        let checker = WcagChecker::new(WcagLevel::AA);
        assert!(checker.check_touch_target_size(0.0, 44.0).is_err());
    }

    #[test]
    fn test_touch_target_size_negative() {
        let checker = WcagChecker::new(WcagLevel::AA);
        assert!(checker.check_touch_target_size(-10.0, 44.0).is_err());
    }

    #[test]
    fn test_wcag_level_change() {
        let mut checker = WcagChecker::new(WcagLevel::A);
        assert_eq!(checker.level(), WcagLevel::A);
        checker.set_level(WcagLevel::AAA);
        assert_eq!(checker.level(), WcagLevel::AAA);
    }

    #[test]
    fn test_color_contrast_red_green() {
        let result =
            WcagChecker::check_color_contrast((255, 0, 0), (0, 128, 0)).expect("valid colors");
        assert!(result.ratio > 1.0);
    }

    #[test]
    fn test_color_contrast_blue_yellow() {
        let result =
            WcagChecker::check_color_contrast((0, 0, 255), (255, 255, 0)).expect("valid colors");
        assert!(result.ratio > 1.0);
    }

    #[test]
    fn test_color_contrast_symmetry() {
        let result1 =
            WcagChecker::check_color_contrast((0, 0, 0), (255, 255, 255)).expect("valid");
        let result2 =
            WcagChecker::check_color_contrast((255, 255, 255), (0, 0, 0)).expect("valid");
        assert_eq!(result1.ratio, result2.ratio);
    }

    #[test]
    fn test_touch_target_width_only() {
        let checker = WcagChecker::new(WcagLevel::AA);
        assert!(!checker.check_touch_target_size(44.0, 20.0).unwrap());
    }

    #[test]
    fn test_touch_target_height_only() {
        let checker = WcagChecker::new(WcagLevel::AA);
        assert!(!checker.check_touch_target_size(20.0, 44.0).unwrap());
    }
}
