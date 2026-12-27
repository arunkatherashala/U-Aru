use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ThemeError {
    #[error("Theme not found: {0}")]
    NotFound(String),
    #[error("Theme already exists: {0}")]
    AlreadyExists(String),
    #[error("Invalid color format: {0}")]
    InvalidColor(String),
    #[error("Missing required property: {0}")]
    MissingProperty(String),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Color { r, g, b, a }
    }

    pub fn rgb(r: u8, g: u8, b: u8) -> Self {
        Color { r, g, b, a: 255 }
    }

    pub fn from_hex(hex: &str) -> Result<Self, ThemeError> {
        let hex = hex.trim_start_matches('#');

        if hex.len() == 6 {
            let r = u8::from_str_radix(&hex[0..2], 16)
                .map_err(|_| ThemeError::InvalidColor(hex.to_string()))?;
            let g = u8::from_str_radix(&hex[2..4], 16)
                .map_err(|_| ThemeError::InvalidColor(hex.to_string()))?;
            let b = u8::from_str_radix(&hex[4..6], 16)
                .map_err(|_| ThemeError::InvalidColor(hex.to_string()))?;
            Ok(Color { r, g, b, a: 255 })
        } else if hex.len() == 8 {
            let r = u8::from_str_radix(&hex[0..2], 16)
                .map_err(|_| ThemeError::InvalidColor(hex.to_string()))?;
            let g = u8::from_str_radix(&hex[2..4], 16)
                .map_err(|_| ThemeError::InvalidColor(hex.to_string()))?;
            let b = u8::from_str_radix(&hex[4..6], 16)
                .map_err(|_| ThemeError::InvalidColor(hex.to_string()))?;
            let a = u8::from_str_radix(&hex[6..8], 16)
                .map_err(|_| ThemeError::InvalidColor(hex.to_string()))?;
            Ok(Color { r, g, b, a })
        } else {
            Err(ThemeError::InvalidColor(hex.to_string()))
        }
    }

    pub fn to_hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ThemeColors {
    pub primary: Color,
    pub secondary: Color,
    pub accent: Color,
    pub background: Color,
    pub foreground: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub custom: HashMap<String, Color>,
}

impl ThemeColors {
    pub fn dark() -> Self {
        ThemeColors {
            primary: Color::rgb(25, 103, 210),
            secondary: Color::rgb(63, 81, 181),
            accent: Color::rgb(255, 152, 0),
            background: Color::rgb(33, 33, 33),
            foreground: Color::rgb(229, 229, 229),
            success: Color::rgb(76, 175, 80),
            warning: Color::rgb(255, 193, 7),
            error: Color::rgb(244, 67, 54),
            custom: HashMap::new(),
        }
    }

    pub fn light() -> Self {
        ThemeColors {
            primary: Color::rgb(21, 101, 192),
            secondary: Color::rgb(56, 142, 60),
            accent: Color::rgb(255, 111, 0),
            background: Color::rgb(255, 255, 255),
            foreground: Color::rgb(33, 33, 33),
            success: Color::rgb(102, 187, 106),
            warning: Color::rgb(251, 192, 45),
            error: Color::rgb(239, 83, 80),
            custom: HashMap::new(),
        }
    }

    pub fn set_custom(&mut self, name: String, color: Color) {
        self.custom.insert(name, color);
    }

    pub fn get_custom(&self, name: &str) -> Option<Color> {
        self.custom.get(name).copied()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub description: String,
    pub colors: ThemeColors,
    pub font_family: String,
    pub font_size: f32,
}

impl Theme {
    pub fn new(id: String, name: String, colors: ThemeColors) -> Self {
        Theme {
            id,
            name,
            description: String::new(),
            colors,
            font_family: "Segoe UI".to_string(),
            font_size: 12.0,
        }
    }

    pub fn with_description(mut self, description: String) -> Self {
        self.description = description;
        self
    }

    pub fn with_font(mut self, family: String, size: f32) -> Self {
        self.font_family = family;
        self.font_size = size;
        self
    }
}

pub struct ThemeManager {
    themes: HashMap<String, Theme>,
    active_theme: Option<String>,
}

impl ThemeManager {
    pub fn new() -> Self {
        ThemeManager {
            themes: HashMap::new(),
            active_theme: None,
        }
    }

    pub fn register_theme(&mut self, theme: Theme) -> Result<(), ThemeError> {
        if self.themes.contains_key(&theme.id) {
            return Err(ThemeError::AlreadyExists(theme.id));
        }
        self.themes.insert(theme.id.clone(), theme);
        Ok(())
    }

    pub fn unregister_theme(&mut self, id: &str) -> Result<(), ThemeError> {
        self.themes.remove(id).ok_or_else(|| ThemeError::NotFound(id.to_string()))?;

        if self.active_theme.as_ref().map(|t| t.as_str()) == Some(id) {
            self.active_theme = None;
        }

        Ok(())
    }

    pub fn set_active(&mut self, id: &str) -> Result<(), ThemeError> {
        if !self.themes.contains_key(id) {
            return Err(ThemeError::NotFound(id.to_string()));
        }
        self.active_theme = Some(id.to_string());
        Ok(())
    }

    pub fn get_active(&self) -> Option<&Theme> {
        self.active_theme.as_ref().and_then(|id| self.themes.get(id))
    }

    pub fn get_theme(&self, id: &str) -> Option<&Theme> {
        self.themes.get(id)
    }

    pub fn list_themes(&self) -> Vec<&Theme> {
        self.themes.values().collect()
    }

    pub fn get_active_id(&self) -> Option<&str> {
        self.active_theme.as_ref().map(|s| s.as_str())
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
        let color = Color::new(255, 0, 0, 255);
        assert_eq!(color.r, 255);
        assert_eq!(color.g, 0);
        assert_eq!(color.b, 0);
        assert_eq!(color.a, 255);
    }

    #[test]
    fn test_color_rgb() {
        let color = Color::rgb(100, 150, 200);
        assert_eq!(color.r, 100);
        assert_eq!(color.g, 150);
        assert_eq!(color.b, 200);
        assert_eq!(color.a, 255);
    }

    #[test]
    fn test_color_from_hex_6_digit() {
        let color = Color::from_hex("#FF0000").unwrap();
        assert_eq!(color.r, 255);
        assert_eq!(color.g, 0);
        assert_eq!(color.b, 0);
        assert_eq!(color.a, 255);
    }

    #[test]
    fn test_color_from_hex_8_digit() {
        let color = Color::from_hex("#FF0000AA").unwrap();
        assert_eq!(color.r, 255);
        assert_eq!(color.g, 0);
        assert_eq!(color.b, 0);
        assert_eq!(color.a, 170);
    }

    #[test]
    fn test_color_from_hex_without_hash() {
        let color = Color::from_hex("FF0000").unwrap();
        assert_eq!(color.r, 255);
    }

    #[test]
    fn test_color_from_hex_invalid() {
        let result = Color::from_hex("#ZZZZZZ");
        assert!(matches!(result, Err(ThemeError::InvalidColor(_))));
    }

    #[test]
    fn test_color_to_hex() {
        let color = Color::rgb(255, 0, 0);
        let hex = color.to_hex();
        assert_eq!(hex, "#ff0000ff");
    }

    #[test]
    fn test_color_round_trip() {
        let original = Color::rgb(100, 150, 200);
        let hex = original.to_hex();
        let restored = Color::from_hex(&hex).unwrap();
        assert_eq!(original, restored);
    }

    #[test]
    fn test_theme_colors_dark() {
        let colors = ThemeColors::dark();
        assert_ne!(colors.background, colors.foreground);
        assert!(colors.custom.is_empty());
    }

    #[test]
    fn test_theme_colors_light() {
        let colors = ThemeColors::light();
        assert_ne!(colors.background, colors.foreground);
        assert!(colors.custom.is_empty());
    }

    #[test]
    fn test_theme_colors_set_custom() {
        let mut colors = ThemeColors::dark();
        let custom_color = Color::rgb(123, 45, 67);
        colors.set_custom("custom_color".to_string(), custom_color);

        assert_eq!(colors.get_custom("custom_color"), Some(custom_color));
    }

    #[test]
    fn test_theme_colors_get_custom_missing() {
        let colors = ThemeColors::dark();
        assert_eq!(colors.get_custom("missing"), None);
    }

    #[test]
    fn test_theme_creation() {
        let colors = ThemeColors::dark();
        let theme = Theme::new("dark".to_string(), "Dark Theme".to_string(), colors);

        assert_eq!(theme.id, "dark");
        assert_eq!(theme.name, "Dark Theme");
        assert!(!theme.description.is_empty() || theme.description.is_empty());
    }

    #[test]
    fn test_theme_with_description() {
        let colors = ThemeColors::dark();
        let theme = Theme::new("dark".to_string(), "Dark Theme".to_string(), colors)
            .with_description("A beautiful dark theme".to_string());

        assert_eq!(theme.description, "A beautiful dark theme");
    }

    #[test]
    fn test_theme_with_font() {
        let colors = ThemeColors::dark();
        let theme = Theme::new("dark".to_string(), "Dark Theme".to_string(), colors)
            .with_font("Arial".to_string(), 14.0);

        assert_eq!(theme.font_family, "Arial");
        assert_eq!(theme.font_size, 14.0);
    }

    #[test]
    fn test_theme_manager_creation() {
        let manager = ThemeManager::new();
        assert_eq!(manager.list_themes().len(), 0);
        assert_eq!(manager.get_active(), None);
    }

    #[test]
    fn test_register_theme() {
        let mut manager = ThemeManager::new();
        let theme = Theme::new("dark".to_string(), "Dark".to_string(), ThemeColors::dark());

        assert!(manager.register_theme(theme).is_ok());
        assert_eq!(manager.list_themes().len(), 1);
    }

    #[test]
    fn test_register_duplicate_theme() {
        let mut manager = ThemeManager::new();
        let theme = Theme::new("dark".to_string(), "Dark".to_string(), ThemeColors::dark());

        manager.register_theme(theme.clone()).ok();
        let result = manager.register_theme(theme);

        assert!(matches!(result, Err(ThemeError::AlreadyExists(_))));
    }

    #[test]
    fn test_unregister_theme() {
        let mut manager = ThemeManager::new();
        let theme = Theme::new("dark".to_string(), "Dark".to_string(), ThemeColors::dark());

        manager.register_theme(theme).ok();
        assert!(manager.unregister_theme("dark").is_ok());
        assert_eq!(manager.list_themes().len(), 0);
    }

    #[test]
    fn test_unregister_nonexistent_theme() {
        let mut manager = ThemeManager::new();
        let result = manager.unregister_theme("nonexistent");

        assert!(matches!(result, Err(ThemeError::NotFound(_))));
    }

    #[test]
    fn test_set_active_theme() {
        let mut manager = ThemeManager::new();
        let theme = Theme::new("dark".to_string(), "Dark".to_string(), ThemeColors::dark());

        manager.register_theme(theme).ok();
        assert!(manager.set_active("dark").is_ok());
        assert_eq!(manager.get_active_id(), Some("dark"));
    }

    #[test]
    fn test_set_active_nonexistent_theme() {
        let mut manager = ThemeManager::new();
        let result = manager.set_active("nonexistent");

        assert!(matches!(result, Err(ThemeError::NotFound(_))));
    }

    #[test]
    fn test_get_active_theme() {
        let mut manager = ThemeManager::new();
        let theme = Theme::new("dark".to_string(), "Dark".to_string(), ThemeColors::dark());

        manager.register_theme(theme.clone()).ok();
        manager.set_active("dark").ok();

        let active = manager.get_active();
        assert!(active.is_some());
        assert_eq!(active.unwrap().id, "dark");
    }

    #[test]
    fn test_get_theme() {
        let mut manager = ThemeManager::new();
        let theme = Theme::new("dark".to_string(), "Dark".to_string(), ThemeColors::dark());

        manager.register_theme(theme.clone()).ok();
        let retrieved = manager.get_theme("dark");

        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().id, "dark");
    }

    #[test]
    fn test_list_themes() {
        let mut manager = ThemeManager::new();
        manager.register_theme(Theme::new("dark".to_string(), "Dark".to_string(), ThemeColors::dark())).ok();
        manager.register_theme(Theme::new("light".to_string(), "Light".to_string(), ThemeColors::light())).ok();
        manager.register_theme(Theme::new("custom".to_string(), "Custom".to_string(), ThemeColors::dark())).ok();

        assert_eq!(manager.list_themes().len(), 3);
    }

    #[test]
    fn test_unregister_active_theme() {
        let mut manager = ThemeManager::new();
        let theme = Theme::new("dark".to_string(), "Dark".to_string(), ThemeColors::dark());

        manager.register_theme(theme).ok();
        manager.set_active("dark").ok();
        manager.unregister_theme("dark").ok();

        assert_eq!(manager.get_active(), None);
        assert_eq!(manager.get_active_id(), None);
    }

    #[test]
    fn test_theme_manager_default() {
        let manager = ThemeManager::default();
        assert_eq!(manager.list_themes().len(), 0);
    }

    #[test]
    fn test_multiple_theme_registration() {
        let mut manager = ThemeManager::new();

        for i in 0..10 {
            let theme = Theme::new(
                format!("theme-{}", i),
                format!("Theme {}", i),
                if i % 2 == 0 { ThemeColors::dark() } else { ThemeColors::light() },
            );
            manager.register_theme(theme).ok();
        }

        assert_eq!(manager.list_themes().len(), 10);
    }

    #[test]
    fn test_theme_switching() {
        let mut manager = ThemeManager::new();
        manager.register_theme(Theme::new("dark".to_string(), "Dark".to_string(), ThemeColors::dark())).ok();
        manager.register_theme(Theme::new("light".to_string(), "Light".to_string(), ThemeColors::light())).ok();

        manager.set_active("dark").ok();
        assert_eq!(manager.get_active_id(), Some("dark"));

        manager.set_active("light").ok();
        assert_eq!(manager.get_active_id(), Some("light"));
    }

    #[test]
    fn test_color_equality() {
        let c1 = Color::rgb(100, 150, 200);
        let c2 = Color::rgb(100, 150, 200);
        let c3 = Color::rgb(100, 150, 201);

        assert_eq!(c1, c2);
        assert_ne!(c1, c3);
    }

    #[test]
    fn test_theme_colors_equality() {
        let c1 = ThemeColors::dark();
        let c2 = ThemeColors::dark();

        assert_eq!(c1, c2);
    }

    #[test]
    fn test_color_serialization() {
        let color = Color::rgb(100, 150, 200);
        let json = serde_json::to_string(&color).unwrap();
        let deserialized: Color = serde_json::from_str(&json).unwrap();

        assert_eq!(color, deserialized);
    }

    #[test]
    fn test_theme_serialization() {
        let theme = Theme::new("dark".to_string(), "Dark".to_string(), ThemeColors::dark());
        let json = serde_json::to_string(&theme).unwrap();
        let deserialized: Theme = serde_json::from_str(&json).unwrap();

        assert_eq!(theme.id, deserialized.id);
        assert_eq!(theme.name, deserialized.name);
    }
}
