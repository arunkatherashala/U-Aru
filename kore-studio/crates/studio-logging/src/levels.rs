//! Log level management and severity control
//!
//! Provides comprehensive log level definitions and filtering logic.

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::str::FromStr;

/// Log level enumeration with severity ordering
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Level {
    /// Trace level - most detailed, lowest priority
    Trace = 0,
    /// Debug level - debugging information
    Debug = 1,
    /// Info level - general information
    Info = 2,
    /// Warning level - warning messages
    Warn = 3,
    /// Error level - error messages
    Error = 4,
    /// Fatal level - fatal errors, highest priority
    Fatal = 5,
}

impl Level {
    /// Get human-readable name for the level
    pub fn name(&self) -> &'static str {
        match self {
            Level::Trace => "TRACE",
            Level::Debug => "DEBUG",
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Error => "ERROR",
            Level::Fatal => "FATAL",
        }
    }

    /// Get numeric severity value
    pub fn severity(&self) -> u32 {
        *self as u32
    }

    /// Check if this level is at least as severe as the threshold
    pub fn should_log(&self, threshold: &Level) -> bool {
        self >= threshold
    }

    /// Get all levels in order
    pub fn all() -> Vec<Level> {
        vec![
            Level::Trace,
            Level::Debug,
            Level::Info,
            Level::Warn,
            Level::Error,
            Level::Fatal,
        ]
    }

    /// Parse from string (case-insensitive)
    pub fn from_string(s: &str) -> Option<Level> {
        match s.to_uppercase().as_str() {
            "TRACE" => Some(Level::Trace),
            "DEBUG" => Some(Level::Debug),
            "INFO" => Some(Level::Info),
            "WARN" | "WARNING" => Some(Level::Warn),
            "ERROR" => Some(Level::Error),
            "FATAL" => Some(Level::Fatal),
            _ => None,
        }
    }

    /// Check if this level is more severe than another
    pub fn is_more_severe_than(&self, other: Level) -> bool {
        self > &other
    }

    /// Check if this level is less severe than another
    pub fn is_less_severe_than(&self, other: Level) -> bool {
        self < &other
    }
}

impl Default for Level {
    fn default() -> Self {
        Level::Info
    }
}

impl std::fmt::Display for Level {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

impl FromStr for Level {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Level::from_string(s).ok_or_else(|| format!("Invalid log level: {}", s))
    }
}

/// LogLevel trait for custom severity levels
pub trait LogLevel {
    fn level_value(&self) -> u32;
    fn level_name(&self) -> String;
    fn should_log_at(&self, threshold: u32) -> bool;
}

impl LogLevel for Level {
    fn level_value(&self) -> u32 {
        self.severity()
    }

    fn level_name(&self) -> String {
        self.name().to_string()
    }

    fn should_log_at(&self, threshold: u32) -> bool {
        self.level_value() >= threshold
    }
}

/// Level configuration for different components
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelConfig {
    pub default_level: Level,
    pub component_levels: std::collections::HashMap<String, Level>,
}

impl LevelConfig {
    pub fn new(default_level: Level) -> Self {
        LevelConfig {
            default_level,
            component_levels: std::collections::HashMap::new(),
        }
    }

    pub fn get_level(&self, component: &str) -> Level {
        self.component_levels
            .get(component)
            .copied()
            .unwrap_or(self.default_level)
    }

    pub fn set_component_level(&mut self, component: String, level: Level) {
        self.component_levels.insert(component, level);
    }

    pub fn should_log(&self, component: &str, level: Level) -> bool {
        let threshold = self.get_level(component);
        level.should_log(&threshold)
    }
}

impl Default for LevelConfig {
    fn default() -> Self {
        LevelConfig::new(Level::Info)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_level_names() {
        assert_eq!(Level::Trace.name(), "TRACE");
        assert_eq!(Level::Debug.name(), "DEBUG");
        assert_eq!(Level::Info.name(), "INFO");
        assert_eq!(Level::Warn.name(), "WARN");
        assert_eq!(Level::Error.name(), "ERROR");
        assert_eq!(Level::Fatal.name(), "FATAL");
    }

    #[test]
    fn test_level_severity() {
        assert_eq!(Level::Trace.severity(), 0);
        assert_eq!(Level::Debug.severity(), 1);
        assert_eq!(Level::Info.severity(), 2);
        assert_eq!(Level::Warn.severity(), 3);
        assert_eq!(Level::Error.severity(), 4);
        assert_eq!(Level::Fatal.severity(), 5);
    }

    #[test]
    fn test_level_ordering() {
        assert!(Level::Trace < Level::Debug);
        assert!(Level::Debug < Level::Info);
        assert!(Level::Info < Level::Warn);
        assert!(Level::Warn < Level::Error);
        assert!(Level::Error < Level::Fatal);
    }

    #[test]
    fn test_level_should_log() {
        assert!(Level::Error.should_log(&Level::Warn));
        assert!(Level::Warn.should_log(&Level::Warn));
        assert!(!Level::Info.should_log(&Level::Warn));
        assert!(!Level::Debug.should_log(&Level::Info));
    }

    #[test]
    fn test_level_from_string() {
        assert_eq!(Level::from_string("trace"), Some(Level::Trace));
        assert_eq!(Level::from_string("DEBUG"), Some(Level::Debug));
        assert_eq!(Level::from_string("Info"), Some(Level::Info));
        assert_eq!(Level::from_string("WARN"), Some(Level::Warn));
        assert_eq!(Level::from_string("warning"), Some(Level::Warn));
        assert_eq!(Level::from_string("ERROR"), Some(Level::Error));
        assert_eq!(Level::from_string("FATAL"), Some(Level::Fatal));
    }

    #[test]
    fn test_level_from_string_invalid() {
        assert_eq!(Level::from_string("invalid"), None);
        assert_eq!(Level::from_string(""), None);
    }

    #[test]
    fn test_level_is_more_severe() {
        assert!(Level::Error.is_more_severe_than(Level::Info));
        assert!(Level::Fatal.is_more_severe_than(Level::Trace));
        assert!(!Level::Debug.is_more_severe_than(Level::Info));
    }

    #[test]
    fn test_level_is_less_severe() {
        assert!(Level::Debug.is_less_severe_than(Level::Info));
        assert!(Level::Trace.is_less_severe_than(Level::Fatal));
        assert!(!Level::Error.is_less_severe_than(Level::Info));
    }

    #[test]
    fn test_level_all() {
        let all = Level::all();
        assert_eq!(all.len(), 6);
        assert_eq!(all[0], Level::Trace);
        assert_eq!(all[5], Level::Fatal);
    }

    #[test]
    fn test_level_display() {
        assert_eq!(Level::Info.to_string(), "INFO");
        assert_eq!(Level::Debug.to_string(), "DEBUG");
    }

    #[test]
    fn test_level_from_str() {
        assert_eq!("trace".parse::<Level>().unwrap(), Level::Trace);
        assert_eq!("INFO".parse::<Level>().unwrap(), Level::Info);
        assert!("invalid".parse::<Level>().is_err());
    }

    #[test]
    fn test_level_default() {
        assert_eq!(Level::default(), Level::Info);
    }

    #[test]
    fn test_level_config_creation() {
        let config = LevelConfig::new(Level::Debug);
        assert_eq!(config.default_level, Level::Debug);
        assert_eq!(config.component_levels.len(), 0);
    }

    #[test]
    fn test_level_config_default() {
        let config = LevelConfig::default();
        assert_eq!(config.default_level, Level::Info);
    }

    #[test]
    fn test_level_config_get_level() {
        let config = LevelConfig::new(Level::Info);
        assert_eq!(config.get_level("unknown"), Level::Info);
    }

    #[test]
    fn test_level_config_set_component_level() {
        let mut config = LevelConfig::new(Level::Info);
        config.set_component_level("app.module".to_string(), Level::Debug);

        assert_eq!(config.get_level("app.module"), Level::Debug);
        assert_eq!(config.get_level("other.module"), Level::Info);
    }

    #[test]
    fn test_level_config_should_log() {
        let mut config = LevelConfig::new(Level::Warn);
        config.set_component_level("debug_module".to_string(), Level::Debug);

        assert!(!config.should_log("default", Level::Info));
        assert!(config.should_log("default", Level::Warn));
        assert!(config.should_log("debug_module", Level::Debug));
    }

    #[test]
    fn test_level_config_multiple_components() {
        let mut config = LevelConfig::new(Level::Info);
        config.set_component_level("app.auth".to_string(), Level::Debug);
        config.set_component_level("app.render".to_string(), Level::Error);

        assert_eq!(config.get_level("app.auth"), Level::Debug);
        assert_eq!(config.get_level("app.render"), Level::Error);
        assert_eq!(config.get_level("app.other"), Level::Info);
    }

    #[test]
    fn test_loglevel_trait() {
        let level = Level::Warn;
        assert_eq!(level.level_value(), 3);
        assert_eq!(level.level_name(), "WARN");
        assert!(level.should_log_at(3));
        assert!(!level.should_log_at(4));
    }

    #[test]
    fn test_level_config_clone() {
        let mut config = LevelConfig::new(Level::Debug);
        config.set_component_level("module".to_string(), Level::Trace);

        let cloned = config.clone();
        assert_eq!(cloned.default_level, Level::Debug);
        assert_eq!(cloned.get_level("module"), Level::Trace);
    }

    #[test]
    fn test_level_comparison_operations() {
        assert_eq!(Level::Info.cmp(&Level::Debug), Ordering::Greater);
        assert_eq!(Level::Debug.cmp(&Level::Debug), Ordering::Equal);
        assert_eq!(Level::Debug.cmp(&Level::Info), Ordering::Less);
    }

    #[test]
    fn test_level_hash() {
        use std::collections::HashSet;
        let mut set = HashSet::new();
        set.insert(Level::Info);
        set.insert(Level::Debug);
        set.insert(Level::Info);

        assert_eq!(set.len(), 2);
        assert!(set.contains(&Level::Info));
    }
}
