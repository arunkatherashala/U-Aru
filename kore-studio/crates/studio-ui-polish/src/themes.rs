//! Theme management system for KORE Studio UI

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Color { r, g, b, a: 255 }
    }

    pub fn with_alpha(r: u8, g: u8, b: u8, a: u8) -> Self {
        Color { r, g, b, a }
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        if hex.len() != 7 || !hex.starts_with('#') {
            return None;
        }
        let r = u8::from_str_radix(&hex[1..3], 16).ok()?;
        let g = u8::from_str_radix(&hex[3..5], 16).ok()?;
        let b = u8::from_str_radix(&hex[5..7], 16).ok()?;
        Some(Color { r, g, b, a: 255 })
    }

    pub fn to_hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    pub fn brightness(&self) -> f32 {
        (self.r as f32 * 0.299 + self.g as f32 * 0.587 + self.b as f32 * 0.114) / 255.0
    }

    pub fn is_dark(&self) -> bool {
        self.brightness() < 0.5
    }
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub name: String,
    pub colors: HashMap<String, Color>,
}

impl Theme {
    pub fn new(name: &str) -> Self {
        Theme {
            name: name.to_string(),
            colors: HashMap::new(),
        }
    }

    pub fn set_color(&mut self, key: &str, color: Color) {
        self.colors.insert(key.to_string(), color);
    }

    pub fn get_color(&self, key: &str) -> Option<Color> {
        self.colors.get(key).cloned()
    }

    pub fn has_color(&self, key: &str) -> bool {
        self.colors.contains_key(key)
    }

    pub fn create_light_theme() -> Self {
        let mut theme = Theme::new("Light");
        theme.set_color("background", Color::new(255, 255, 255));
        theme.set_color("foreground", Color::new(0, 0, 0));
        theme.set_color("primary", Color::new(0, 102, 204));
        theme.set_color("secondary", Color::new(102, 102, 102));
        theme.set_color("accent", Color::new(255, 153, 0));
        theme
    }

    pub fn create_dark_theme() -> Self {
        let mut theme = Theme::new("Dark");
        theme.set_color("background", Color::new(30, 30, 30));
        theme.set_color("foreground", Color::new(255, 255, 255));
        theme.set_color("primary", Color::new(100, 180, 255));
        theme.set_color("secondary", Color::new(150, 150, 150));
        theme.set_color("accent", Color::new(255, 180, 50));
        theme
    }
}

pub struct ThemeManager {
    themes: HashMap<String, Theme>,
    current_theme: String,
}

impl ThemeManager {
    pub fn new() -> Self {
        let mut manager = ThemeManager {
            themes: HashMap::new(),
            current_theme: "Light".to_string(),
        };
        manager.themes.insert("Light".to_string(), Theme::create_light_theme());
        manager.themes.insert("Dark".to_string(), Theme::create_dark_theme());
        manager
    }

    pub fn register_theme(&mut self, theme: Theme) {
        self.themes.insert(theme.name.clone(), theme);
    }

    pub fn switch_theme(&mut self, name: &str) -> bool {
        if self.themes.contains_key(name) {
            self.current_theme = name.to_string();
            true
        } else {
            false
        }
    }

    pub fn get_current_theme(&self) -> Option<&Theme> {
        self.themes.get(&self.current_theme)
    }

    pub fn get_theme(&self, name: &str) -> Option<&Theme> {
        self.themes.get(name)
    }

    pub fn list_themes(&self) -> Vec<String> {
        let mut themes: Vec<String> = self.themes.keys().cloned().collect();
        themes.sort();
        themes
    }

    pub fn theme_count(&self) -> usize {
        self.themes.len()
    }
}

impl Default for ThemeManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_creation() {
        let color = Color::new(255, 128, 64);
        assert_eq!(color.r, 255);
        assert_eq!(color.g, 128);
        assert_eq!(color.b, 64);
        assert_eq!(color.a, 255);
    }

    #[test]
    fn test_color_with_alpha() {
        let color = Color::with_alpha(100, 150, 200, 128);
        assert_eq!(color.a, 128);
    }

    #[test]
    fn test_color_from_hex_valid() {
        let color = Color::from_hex("#FF8040").unwrap();
        assert_eq!(color.r, 255);
        assert_eq!(color.g, 128);
        assert_eq!(color.b, 64);
    }

    #[test]
    fn test_color_from_hex_lowercase() {
        let color = Color::from_hex("#ff8040").unwrap();
        assert_eq!(color.r, 255);
        assert_eq!(color.g, 128);
    }

    #[test]
    fn test_color_from_hex_invalid_format() {
        assert!(Color::from_hex("FF8040").is_none());
        assert!(Color::from_hex("#FF804").is_none());
        assert!(Color::from_hex("#FF8040FF").is_none());
    }

    #[test]
    fn test_color_from_hex_invalid_chars() {
        assert!(Color::from_hex("#ZZGGGG").is_none());
    }

    #[test]
    fn test_color_to_hex() {
        let color = Color::new(255, 128, 64);
        assert_eq!(color.to_hex(), "#ff8040");
    }

    #[test]
    fn test_color_brightness_white() {
        let white = Color::new(255, 255, 255);
        assert_eq!(white.brightness(), 1.0);
    }

    #[test]
    fn test_color_brightness_black() {
        let black = Color::new(0, 0, 0);
        assert_eq!(black.brightness(), 0.0);
    }

    #[test]
    fn test_color_is_dark() {
        let dark = Color::new(50, 50, 50);
        assert!(dark.is_dark());
    }

    #[test]
    fn test_color_is_light() {
        let light = Color::new(200, 200, 200);
        assert!(!light.is_dark());
    }

    #[test]
    fn test_color_equality() {
        let c1 = Color::new(255, 128, 64);
        let c2 = Color::new(255, 128, 64);
        assert_eq!(c1, c2);
    }

    #[test]
    fn test_theme_creation() {
        let theme = Theme::new("Custom");
        assert_eq!(theme.name, "Custom");
        assert_eq!(theme.colors.len(), 0);
    }

    #[test]
    fn test_theme_set_and_get_color() {
        let mut theme = Theme::new("Test");
        let color = Color::new(255, 0, 0);
        theme.set_color("red", color.clone());
        assert_eq!(theme.get_color("red"), Some(color));
    }

    #[test]
    fn test_theme_get_nonexistent_color() {
        let theme = Theme::new("Test");
        assert!(theme.get_color("nonexistent").is_none());
    }

    #[test]
    fn test_theme_has_color() {
        let mut theme = Theme::new("Test");
        theme.set_color("primary", Color::new(0, 102, 204));
        assert!(theme.has_color("primary"));
        assert!(!theme.has_color("secondary"));
    }

    #[test]
    fn test_light_theme_creation() {
        let theme = Theme::create_light_theme();
        assert_eq!(theme.name, "Light");
        assert!(theme.has_color("background"));
        assert!(theme.has_color("foreground"));
        assert!(theme.has_color("primary"));
        assert!(theme.has_color("secondary"));
        assert!(theme.has_color("accent"));
    }

    #[test]
    fn test_dark_theme_creation() {
        let theme = Theme::create_dark_theme();
        assert_eq!(theme.name, "Dark");
        assert!(theme.has_color("background"));
        assert!(theme.has_color("foreground"));
    }

    #[test]
    fn test_light_theme_colors() {
        let theme = Theme::create_light_theme();
        let bg = theme.get_color("background").unwrap();
        assert!(!bg.is_dark());
        let fg = theme.get_color("foreground").unwrap();
        assert!(fg.is_dark());
    }

    #[test]
    fn test_dark_theme_colors() {
        let theme = Theme::create_dark_theme();
        let bg = theme.get_color("background").unwrap();
        assert!(bg.is_dark());
        let fg = theme.get_color("foreground").unwrap();
        assert!(!fg.is_dark());
    }

    #[test]
    fn test_theme_manager_creation() {
        let manager = ThemeManager::new();
        assert_eq!(manager.current_theme, "Light");
        assert_eq!(manager.theme_count(), 2);
    }

    #[test]
    fn test_theme_manager_register_theme() {
        let mut manager = ThemeManager::new();
        let custom = Theme::new("Custom");
        manager.register_theme(custom);
        assert_eq!(manager.theme_count(), 3);
    }

    #[test]
    fn test_theme_manager_switch_theme_valid() {
        let mut manager = ThemeManager::new();
        assert!(manager.switch_theme("Dark"));
        assert_eq!(manager.current_theme, "Dark");
    }

    #[test]
    fn test_theme_manager_switch_theme_invalid() {
        let mut manager = ThemeManager::new();
        assert!(!manager.switch_theme("Nonexistent"));
        assert_eq!(manager.current_theme, "Light");
    }

    #[test]
    fn test_theme_manager_get_current_theme() {
        let manager = ThemeManager::new();
        let theme = manager.get_current_theme().unwrap();
        assert_eq!(theme.name, "Light");
    }

    #[test]
    fn test_theme_manager_get_theme() {
        let manager = ThemeManager::new();
        let theme = manager.get_theme("Dark").unwrap();
        assert_eq!(theme.name, "Dark");
    }

    #[test]
    fn test_theme_manager_get_nonexistent_theme() {
        let manager = ThemeManager::new();
        assert!(manager.get_theme("Nonexistent").is_none());
    }

    #[test]
    fn test_theme_manager_list_themes() {
        let manager = ThemeManager::new();
        let themes = manager.list_themes();
        assert_eq!(themes.len(), 2);
        assert!(themes.contains(&"Light".to_string()));
        assert!(themes.contains(&"Dark".to_string()));
    }

    #[test]
    fn test_theme_manager_default() {
        let manager = ThemeManager::default();
        assert_eq!(manager.theme_count(), 2);
    }

    #[test]
    fn test_color_roundtrip_hex() {
        let original = Color::new(42, 100, 200);
        let hex = original.to_hex();
        let recovered = Color::from_hex(&hex).unwrap();
        assert_eq!(original, recovered);
    }

    #[test]
    fn test_theme_multiple_colors() {
        let mut theme = Theme::new("Multi");
        theme.set_color("color1", Color::new(255, 0, 0));
        theme.set_color("color2", Color::new(0, 255, 0));
        theme.set_color("color3", Color::new(0, 0, 255));
        assert_eq!(theme.colors.len(), 3);
    }

    #[test]
    fn test_theme_color_override() {
        let mut theme = Theme::new("Override");
        let color1 = Color::new(255, 0, 0);
        let color2 = Color::new(0, 255, 0);
        theme.set_color("primary", color1);
        theme.set_color("primary", color2.clone());
        assert_eq!(theme.get_color("primary"), Some(color2));
    }

    #[test]
    fn test_color_brightness_range() {
        let mid = Color::new(128, 128, 128);
        let brightness = mid.brightness();
        assert!(brightness > 0.4 && brightness < 0.6);
    }

    #[test]
    fn test_theme_manager_multiple_switches() {
        let mut manager = ThemeManager::new();
        manager.switch_theme("Dark");
        assert_eq!(manager.current_theme, "Dark");
        manager.switch_theme("Light");
        assert_eq!(manager.current_theme, "Light");
        manager.switch_theme("Dark");
        assert_eq!(manager.current_theme, "Dark");
    }

    #[test]
    fn test_color_alpha_default() {
        let color = Color::new(100, 100, 100);
        assert_eq!(color.a, 255);
    }

    #[test]
    fn test_theme_clone() {
        let mut theme1 = Theme::new("Original");
        theme1.set_color("primary", Color::new(255, 0, 0));
        let theme2 = theme1.clone();
        assert_eq!(theme1.name, theme2.name);
        assert_eq!(theme1.get_color("primary"), theme2.get_color("primary"));
    }

    #[test]
    fn test_color_clone() {
        let color1 = Color::new(100, 150, 200);
        let color2 = color1.clone();
        assert_eq!(color1, color2);
    }
}
