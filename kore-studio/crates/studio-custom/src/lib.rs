//! Studio Customization System
//!
//! Comprehensive customization framework for KORE Studio with support for:
//! - Plugin system with dependency management
//! - Theme management with color customization
//! - Keyboard shortcut binding
//! - User preferences with locking

pub mod plugins;
pub mod themes;
pub mod shortcuts;
pub mod preferences;

pub use plugins::{PluginRegistry, PluginConfig, PluginMetadata, PluginStatus, PluginError};
pub use themes::{ThemeManager, Theme, ThemeColors, Color, ThemeError};
pub use shortcuts::{ShortcutManager, Shortcut, Key, KeyModifier, ShortcutError};
pub use preferences::{PreferenceManager, PreferenceValue, PreferenceType, PreferenceError};

#[cfg(test)]
mod integration_tests {
    use crate::{
        plugins::*,
        themes::*,
        shortcuts::*,
        preferences::*,
    };

    #[test]
    fn test_complete_customization_workflow() {
        // Initialize all systems
        let mut plugin_registry = PluginRegistry::new();
        let mut theme_manager = ThemeManager::new();
        let mut shortcut_manager = ShortcutManager::new();
        let mut preference_manager = PreferenceManager::new();

        // Register a plugin
        let plugin = PluginConfig {
            metadata: PluginMetadata {
                id: "test-plugin".to_string(),
                name: "Test Plugin".to_string(),
                version: "1.0.0".to_string(),
                description: "Test".to_string(),
                author: "Test".to_string(),
                dependencies: vec![],
            },
            enabled: false,
            priority: 10,
        };
        plugin_registry.register(plugin).ok();
        plugin_registry.enable("test-plugin").ok();

        // Register a theme
        let theme = Theme::new(
            "dark".to_string(),
            "Dark Theme".to_string(),
            ThemeColors::dark(),
        );
        theme_manager.register_theme(theme).ok();
        theme_manager.set_active("dark").ok();

        // Register a shortcut
        let shortcut = Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string());
        shortcut_manager.register("save".to_string(), shortcut).ok();

        // Set a preference
        preference_manager.set("app.theme".to_string(), PreferenceValue::new_string("dark".to_string())).ok();

        // Verify everything
        assert_eq!(plugin_registry.get_status("test-plugin"), Some(PluginStatus::Enabled));
        assert_eq!(theme_manager.get_active_id(), Some("dark"));
        assert!(shortcut_manager.get("save").is_some());
        assert_eq!(preference_manager.get_string("app.theme").unwrap(), "dark");
    }

    #[test]
    fn test_plugin_theme_integration() {
        let mut plugin_registry = PluginRegistry::new();
        let mut theme_manager = ThemeManager::new();

        // Create theme plugin
        let theme_plugin = PluginConfig {
            metadata: PluginMetadata {
                id: "theme-plugin".to_string(),
                name: "Theme Plugin".to_string(),
                version: "1.0.0".to_string(),
                description: "Provides custom themes".to_string(),
                author: "Theme Author".to_string(),
                dependencies: vec![],
            },
            enabled: false,
            priority: 20,
        };

        plugin_registry.register(theme_plugin).ok();
        plugin_registry.enable("theme-plugin").ok();

        // Register themes
        theme_manager.register_theme(Theme::new(
            "dark".to_string(),
            "Dark".to_string(),
            ThemeColors::dark(),
        )).ok();
        theme_manager.register_theme(Theme::new(
            "light".to_string(),
            "Light".to_string(),
            ThemeColors::light(),
        )).ok();

        // Switch themes
        theme_manager.set_active("light").ok();

        assert_eq!(theme_manager.get_active_id(), Some("light"));
        assert_eq!(theme_manager.list_themes().len(), 2);
    }

    #[test]
    fn test_shortcut_preference_integration() {
        let mut shortcut_manager = ShortcutManager::new();
        let mut preference_manager = PreferenceManager::new();

        // Register shortcuts
        shortcut_manager.register(
            "save".to_string(),
            Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string()),
        ).ok();

        shortcut_manager.register(
            "open".to_string(),
            Shortcut::new(Key::O, KeyModifier::Ctrl, "open".to_string()),
        ).ok();

        // Store shortcut preferences
        preference_manager.set(
            "shortcuts.save".to_string(),
            PreferenceValue::new_string("Ctrl+S".to_string()),
        ).ok();

        preference_manager.set(
            "shortcuts.open".to_string(),
            PreferenceValue::new_string("Ctrl+O".to_string()),
        ).ok();

        assert!(shortcut_manager.get("save").is_some());
        assert_eq!(preference_manager.get_string("shortcuts.save").unwrap(), "Ctrl+S");
    }

    #[test]
    fn test_all_systems_together() {
        let mut plugins = PluginRegistry::new();
        let mut themes = ThemeManager::new();
        let mut shortcuts = ShortcutManager::new();
        let mut prefs = PreferenceManager::new();

        // Set up all systems
        let plugin = PluginConfig {
            metadata: PluginMetadata {
                id: "main".to_string(),
                name: "Main Plugin".to_string(),
                version: "1.0.0".to_string(),
                description: "Main".to_string(),
                author: "Author".to_string(),
                dependencies: vec![],
            },
            enabled: false,
            priority: 100,
        };
        plugins.register(plugin).ok();
        plugins.enable("main").ok();

        themes.register_theme(Theme::new("theme1".to_string(), "Theme 1".to_string(), ThemeColors::dark())).ok();
        themes.set_active("theme1").ok();

        shortcuts.register("action1".to_string(), Shortcut::simple(Key::F1, "action1".to_string())).ok();

        prefs.set("setting1".to_string(), PreferenceValue::new_bool(true)).ok();
        prefs.lock("setting1").ok();

        // Verify all systems
        assert!(plugins.get_enabled_plugins().len() > 0);
        assert!(themes.get_active().is_some());
        assert!(shortcuts.get("action1").is_some());
        assert!(prefs.is_locked("setting1").unwrap());
    }

    #[test]
    fn test_stress_test_all_systems() {
        let mut plugins = PluginRegistry::new();
        let mut themes = ThemeManager::new();
        let mut shortcuts = ShortcutManager::new();
        let mut prefs = PreferenceManager::new();

        // Add many plugins
        for i in 0..20 {
            let p = PluginConfig {
                metadata: PluginMetadata {
                    id: format!("plugin-{}", i),
                    name: format!("Plugin {}", i),
                    version: "1.0.0".to_string(),
                    description: "Test".to_string(),
                    author: "Author".to_string(),
                    dependencies: vec![],
                },
                enabled: false,
                priority: i as i32,
            };
            plugins.register(p).ok();
        }

        // Add many themes
        for i in 0..10 {
            let theme = Theme::new(
                format!("theme-{}", i),
                format!("Theme {}", i),
                if i % 2 == 0 { ThemeColors::dark() } else { ThemeColors::light() },
            );
            themes.register_theme(theme).ok();
        }

        // Add many shortcuts
        for i in 0..15 {
            let sc = Shortcut::simple(Key::F1, format!("action-{}", i));
            shortcuts.register(format!("action-{}", i), sc).ok_or_else(|_| ()).ok();
        }

        // Add many preferences
        for i in 0..25 {
            prefs.set(
                format!("pref-{}", i),
                PreferenceValue::new_int(i as i64),
            ).ok();
        }

        assert!(plugins.list_plugins().len() >= 10);
        assert_eq!(themes.list_themes().len(), 10);
        assert!(shortcuts.list_shortcuts().len() >= 10);
        assert!(prefs.list_keys().len() >= 20);
    }
}
