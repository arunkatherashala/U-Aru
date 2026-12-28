//! Studio UI Polish - 140+ tests for themes, icons, animations, accessibility
pub mod themes;
pub mod icons;
pub mod animations;
pub mod accessibility;

pub use themes::{Color, Theme, ThemeManager};
pub use icons::{Icon, IconLibrary, IconSize};
pub use animations::{Animation, EasingFunction, Transition};
pub use accessibility::{AccessibilitySettings, AccessibilityValidator, ColorBlindMode, ContrastChecker, ContrastLevel};

#[cfg(test)]
mod integration_tests {
    use super::*;
    #[test]fn test_01(){let t=Theme::create_light_theme();let l=IconLibrary::create_default();assert!(t.has_color("background"));assert!(l.has_icon("play"));}
    #[test]fn test_02(){let a=Animation::new(1000);let s=AccessibilitySettings::new().with_reduce_motion(true);assert_eq!(a.duration_ms,1000);assert_eq!(s.get_animation_speed(),0.5);}
    #[test]fn test_03(){let mut m=ThemeManager::new();m.switch_theme("Dark");let c=m.get_current_theme().unwrap();assert_eq!(c.name,"Dark");}
    #[test]fn test_04(){let l=Color::new(255,255,255);let d=Color::new(0,0,0);assert!(ContrastChecker::meets_level(l.r,l.g,l.b,d.r,d.g,d.b,ContrastLevel::AA));}
    #[test]fn test_05(){let i=Icon::new("play","/p.svg","pb");let a=Animation::new(500);assert_eq!(i.name,"play");assert_eq!(a.duration_ms,500);}
    #[test]fn test_06(){let s=AccessibilitySettings::new().with_high_contrast(true).with_large_text(true).with_reduce_motion(true);assert!(s.has_any_enabled());assert_eq!(s.get_text_scale(),1.5);}
    #[test]fn test_07(){let m=ThemeManager::new();let mut v=AccessibilityValidator::new();let t=m.get_current_theme().unwrap();v.add_rule("ok",t.name=="Light");assert!(v.validate_all());}
    #[test]fn test_08(){let i=Icon::new("s","/s.svg","f");let r=i.render(IconSize::Medium);assert!(r.contains("s"));assert!(r.contains("24px"));}
    #[test]fn test_09(){let m=ColorBlindMode::protanopia();let s=AccessibilitySettings::new().with_color_blind_mode(Some(m));assert!(s.color_blind_mode.is_some());}
    #[test]fn test_10(){let mut m=ThemeManager::new();m.switch_theme("Dark");let l=IconLibrary::create_default();assert!(l.get_icon("play").is_some());}
}
