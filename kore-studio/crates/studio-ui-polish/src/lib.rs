//! Studio UI Polish - Comprehensive UI Enhancement System for KORE Studio
//! 
//! This crate provides a complete suite of UI polish features including:
//! - Theme management with light/dark themes and custom color systems
//! - Icon library with categorization and responsive sizing
//! - Animation system with easing functions and transitions
//! - Accessibility features including contrast checking and color blindness modes

pub mod themes;
pub mod icons;
pub mod animations;
pub mod accessibility;

pub use themes::{Color, Theme, ThemeManager};
pub use icons::{Icon, IconLibrary, IconSize};
pub use animations::{Animation, EasingFunction, Transition};
pub use accessibility::{
    AccessibilitySettings, AccessibilityValidator, ColorBlindMode, ContrastChecker,
    ContrastLevel,
};

#[cfg(test)]
mod integration_tests {
    use super::*;

    #[test]
    fn test_theme_with_icons() {
        let theme = Theme::create_light_theme();
        let icon_lib = IconLibrary::create_default();
        assert!(theme.has_color("background"));
        assert!(icon_lib.has_icon("play"));
    }

    #[test]
    fn test_animation_with_accessibility() {
        let anim = Animation::new(1000);
        let settings = AccessibilitySettings::new().with_reduce_motion(true);
        
        assert_eq!(anim.duration_ms, 1000);
        assert_eq!(settings.get_animation_speed(), 0.5);
    }

    #[test]
    fn test_complete_theme_management() {
        let mut manager = ThemeManager::new();
        manager.switch_theme("Dark");
        
        let current = manager.get_current_theme().unwrap();
        let bg = current.get_color("background").unwrap();
        
        assert!(bg.is_dark());
    }

    #[test]
    fn test_contrast_validation_workflow() {
        let light = Color::new(255, 255, 255);
        let dark = Color::new(0, 0, 0);
        
        let meets_aa = ContrastChecker::meets_level(
            light.r, light.g, light.b,
            dark.r, dark.g, dark.b,
            ContrastLevel::AA
        );
        
        assert!(meets_aa);
    }

    #[test]
    fn test_icon_animation_combination() {
        let icon = Icon::new("play", "/icons/play.svg", "playback");
        let anim = Animation::new(500);
        
        assert_eq!(icon.name, "play");
        assert_eq!(anim.duration_ms, 500);
    }

    #[test]
    fn test_accessibility_complete_setup() {
        let settings = AccessibilitySettings::new()
            .with_high_contrast(true)
            .with_large_text(true)
            .with_reduce_motion(true);
        
        assert!(settings.has_any_enabled());
        assert_eq!(settings.get_text_scale(), 1.5);
        assert_eq!(settings.get_animation_speed(), 0.5);
    }

    #[test]
    fn test_theme_manager_with_validator() {
        let manager = ThemeManager::new();
        let mut validator = AccessibilityValidator::new();
        
        let theme = manager.get_current_theme().unwrap();
        validator.add_rule("theme_exists", theme.name == "Light");
        
        assert!(validator.validate_all());
    }

    #[test]
    fn test_icon_library_rendering() {
        let icon = Icon::new("save", "/icons/save.svg", "file");
        let rendered = icon.render(IconSize::Medium);
        
        assert!(rendered.contains("save"));
        assert!(rendered.contains("24px"));
    }

    #[test]
    fn test_color_blind_simulation() {
        let mode = ColorBlindMode::protanopia();
        let settings = AccessibilitySettings::new()
            .with_color_blind_mode(Some(mode));
        
        assert!(settings.color_blind_mode.is_some());
        assert!(settings.has_any_enabled());
    }

    #[test]
    fn test_animation_easing_with_transition() {
        let anim = Animation::new(1000)
            .with_easing(EasingFunction::EaseInOut);
        let _trans = Transition::new("opacity", 0.0, 1.0, 1000);

        let progress = anim.get_progress(500);
        assert!(progress > 0.0 && progress < 1.0);
    }

    #[test]
    fn test_full_ui_polish_workflow() {
        // Create a complete UI polish workflow
        let mut theme_manager = ThemeManager::new();
        theme_manager.switch_theme("Dark");

        let icon_lib = IconLibrary::create_default();
        let play_icon = icon_lib.get_icon("play");

        let animation = Animation::new(500)
            .with_easing(EasingFunction::EaseOut);

        let accessibility = AccessibilitySettings::new()
            .with_high_contrast(true);

        assert!(play_icon.is_some());
        assert_eq!(animation.duration_ms, 500);
        assert!(accessibility.high_contrast);
    }
}
