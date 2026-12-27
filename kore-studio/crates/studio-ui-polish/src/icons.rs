//! Icon system for KORE Studio UI

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum IconSize {
    Small,
    Medium,
    Large,
    ExtraLarge,
}

impl IconSize {
    pub fn pixels(&self) -> u32 {
        match self {
            IconSize::Small => 16,
            IconSize::Medium => 24,
            IconSize::Large => 32,
            IconSize::ExtraLarge => 48,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Icon {
    pub name: String,
    pub path: String,
    pub category: String,
}

impl Icon {
    pub fn new(name: &str, path: &str, category: &str) -> Self {
        Icon {
            name: name.to_string(),
            path: path.to_string(),
            category: category.to_string(),
        }
    }

    pub fn render(&self, size: IconSize) -> String {
        format!("<icon name='{}' size='{}px' path='{}' />",
            self.name, size.pixels(), self.path)
    }
}

pub struct IconLibrary {
    icons: HashMap<String, Icon>,
}

impl IconLibrary {
    pub fn new() -> Self {
        IconLibrary {
            icons: HashMap::new(),
        }
    }

    pub fn register_icon(&mut self, icon: Icon) {
        self.icons.insert(icon.name.clone(), icon);
    }

    pub fn get_icon(&self, name: &str) -> Option<&Icon> {
        self.icons.get(name)
    }

    pub fn get_icons_by_category(&self, category: &str) -> Vec<&Icon> {
        self.icons
            .values()
            .filter(|icon| icon.category == category)
            .collect()
    }

    pub fn icon_count(&self) -> usize {
        self.icons.len()
    }

    pub fn has_icon(&self, name: &str) -> bool {
        self.icons.contains_key(name)
    }

    pub fn create_default() -> Self {
        let mut lib = IconLibrary::new();

        // Common icons
        lib.register_icon(Icon::new("play", "/icons/play.svg", "playback"));
        lib.register_icon(Icon::new("pause", "/icons/pause.svg", "playback"));
        lib.register_icon(Icon::new("stop", "/icons/stop.svg", "playback"));
        lib.register_icon(Icon::new("save", "/icons/save.svg", "file"));
        lib.register_icon(Icon::new("open", "/icons/open.svg", "file"));
        lib.register_icon(Icon::new("close", "/icons/close.svg", "file"));
        lib.register_icon(Icon::new("settings", "/icons/settings.svg", "ui"));
        lib.register_icon(Icon::new("help", "/icons/help.svg", "ui"));

        lib
    }
}

impl Default for IconLibrary {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_icon_size_small() {
        assert_eq!(IconSize::Small.pixels(), 16);
    }

    #[test]
    fn test_icon_size_medium() {
        assert_eq!(IconSize::Medium.pixels(), 24);
    }

    #[test]
    fn test_icon_size_large() {
        assert_eq!(IconSize::Large.pixels(), 32);
    }

    #[test]
    fn test_icon_size_extra_large() {
        assert_eq!(IconSize::ExtraLarge.pixels(), 48);
    }

    #[test]
    fn test_icon_creation() {
        let icon = Icon::new("play", "/icons/play.svg", "playback");
        assert_eq!(icon.name, "play");
        assert_eq!(icon.path, "/icons/play.svg");
        assert_eq!(icon.category, "playback");
    }

    #[test]
    fn test_icon_render_small() {
        let icon = Icon::new("play", "/icons/play.svg", "playback");
        let rendered = icon.render(IconSize::Small);
        assert!(rendered.contains("size='16px'"));
    }

    #[test]
    fn test_icon_render_large() {
        let icon = Icon::new("play", "/icons/play.svg", "playback");
        let rendered = icon.render(IconSize::Large);
        assert!(rendered.contains("size='32px'"));
    }

    #[test]
    fn test_icon_render_includes_name() {
        let icon = Icon::new("play", "/icons/play.svg", "playback");
        let rendered = icon.render(IconSize::Medium);
        assert!(rendered.contains("name='play'"));
    }

    #[test]
    fn test_icon_render_includes_path() {
        let icon = Icon::new("play", "/icons/play.svg", "playback");
        let rendered = icon.render(IconSize::Medium);
        assert!(rendered.contains("path='/icons/play.svg'"));
    }

    #[test]
    fn test_icon_library_creation() {
        let lib = IconLibrary::new();
        assert_eq!(lib.icon_count(), 0);
    }

    #[test]
    fn test_icon_library_register() {
        let mut lib = IconLibrary::new();
        let icon = Icon::new("play", "/icons/play.svg", "playback");
        lib.register_icon(icon);
        assert_eq!(lib.icon_count(), 1);
    }

    #[test]
    fn test_icon_library_get_icon() {
        let mut lib = IconLibrary::new();
        let icon = Icon::new("play", "/icons/play.svg", "playback");
        lib.register_icon(icon.clone());
        let retrieved = lib.get_icon("play").unwrap();
        assert_eq!(retrieved.name, "play");
    }

    #[test]
    fn test_icon_library_get_nonexistent_icon() {
        let lib = IconLibrary::new();
        assert!(lib.get_icon("nonexistent").is_none());
    }

    #[test]
    fn test_icon_library_has_icon() {
        let mut lib = IconLibrary::new();
        let icon = Icon::new("play", "/icons/play.svg", "playback");
        lib.register_icon(icon);
        assert!(lib.has_icon("play"));
        assert!(!lib.has_icon("pause"));
    }

    #[test]
    fn test_icon_library_get_by_category() {
        let mut lib = IconLibrary::new();
        lib.register_icon(Icon::new("play", "/icons/play.svg", "playback"));
        lib.register_icon(Icon::new("pause", "/icons/pause.svg", "playback"));
        lib.register_icon(Icon::new("save", "/icons/save.svg", "file"));

        let playback_icons = lib.get_icons_by_category("playback");
        assert_eq!(playback_icons.len(), 2);
    }

    #[test]
    fn test_icon_library_default_creation() {
        let lib = IconLibrary::create_default();
        assert!(lib.icon_count() > 0);
    }

    #[test]
    fn test_icon_library_default_has_play() {
        let lib = IconLibrary::create_default();
        assert!(lib.has_icon("play"));
    }

    #[test]
    fn test_icon_library_default_has_save() {
        let lib = IconLibrary::create_default();
        assert!(lib.has_icon("save"));
    }

    #[test]
    fn test_icon_clone() {
        let icon = Icon::new("play", "/icons/play.svg", "playback");
        let cloned = icon.clone();
        assert_eq!(icon.name, cloned.name);
    }

    #[test]
    fn test_icon_equality() {
        let icon1 = Icon::new("play", "/icons/play.svg", "playback");
        let icon2 = Icon::new("play", "/icons/play.svg", "playback");
        assert_eq!(icon1, icon2);
    }

    #[test]
    fn test_icon_library_default() {
        let lib = IconLibrary::default();
        assert_eq!(lib.icon_count(), 0);
    }
}
