//! Studio Logging - Comprehensive logging system for KORE Studio
//!
//! Provides advanced logging capabilities including:
//! * [`levels`] - Log level management and severity control
//! * [`formatting`] - Flexible log formatting and output formatting
//! * [`rotation`] - Log file rotation policies and management
//! * [`analytics`] - Logging analytics, statistics, and insights

pub mod levels;
pub mod formatting;
pub mod rotation;
pub mod analytics;

pub use levels::{Level, LogLevel};
pub use formatting::{Formatter, LogFormat};
pub use rotation::{RotationPolicy, LogRotation};
pub use analytics::{LogAnalytics, LogStatistics};

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use parking_lot::RwLock;
use chrono::{DateTime, Utc};

/// Comprehensive logging configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    pub level: Level,
    pub format: LogFormat,
    pub rotation_policy: rotation::RotationPolicyType,
    pub analytics_enabled: bool,
    pub buffer_size: usize,
    pub flush_interval_ms: u64,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        LoggingConfig {
            level: Level::Info,
            format: LogFormat::Json,
            rotation_policy: rotation::RotationPolicyType::Daily,
            analytics_enabled: true,
            buffer_size: 10000,
            flush_interval_ms: 5000,
        }
    }
}

/// A single log entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub timestamp: DateTime<Utc>,
    pub level: Level,
    pub message: String,
    pub target: String,
    pub context: std::collections::HashMap<String, String>,
}

impl LogEntry {
    pub fn new(level: Level, message: String, target: String) -> Self {
        LogEntry {
            timestamp: Utc::now(),
            level,
            message,
            target,
            context: std::collections::HashMap::new(),
        }
    }

    pub fn with_context(mut self, key: String, value: String) -> Self {
        self.context.insert(key, value);
        self
    }
}

/// Main logger instance
pub struct Logger {
    config: Arc<RwLock<LoggingConfig>>,
    entries: Arc<RwLock<Vec<LogEntry>>>,
    analytics: Arc<LogAnalytics>,
}

impl Logger {
    pub fn new(config: LoggingConfig) -> Self {
        Logger {
            config: Arc::new(RwLock::new(config)),
            entries: Arc::new(RwLock::new(Vec::new())),
            analytics: Arc::new(LogAnalytics::new()),
        }
    }

    pub fn log(&self, entry: LogEntry) {
        let config = self.config.read();

        // Check if entry level should be logged
        if !entry.level.should_log(&config.level) {
            return;
        }

        // Record analytics
        if config.analytics_enabled {
            self.analytics.record_entry(&entry);
        }

        // Store entry
        let mut entries = self.entries.write();
        entries.push(entry);

        // Enforce buffer limit
        if entries.len() > config.buffer_size {
            entries.remove(0);
        }
    }

    pub fn get_entries(&self) -> Vec<LogEntry> {
        self.entries.read().clone()
    }

    pub fn get_analytics(&self) -> LogStatistics {
        self.analytics.get_statistics()
    }

    pub fn clear(&self) {
        self.entries.write().clear();
    }

    pub fn set_level(&self, level: Level) {
        self.config.write().level = level;
    }

    pub fn get_level(&self) -> Level {
        self.config.read().level
    }
}

impl Default for Logger {
    fn default() -> Self {
        Self::new(LoggingConfig::default())
    }
}

impl Clone for Logger {
    fn clone(&self) -> Self {
        Logger {
            config: Arc::clone(&self.config),
            entries: Arc::clone(&self.entries),
            analytics: Arc::clone(&self.analytics),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logging_config_default() {
        let config = LoggingConfig::default();
        assert_eq!(config.level, Level::Info);
        assert_eq!(config.format, LogFormat::Json);
        assert!(config.analytics_enabled);
        assert_eq!(config.buffer_size, 10000);
        assert_eq!(config.flush_interval_ms, 5000);
    }

    #[test]
    fn test_logging_config_custom() {
        let config = LoggingConfig {
            level: Level::Debug,
            format: LogFormat::Text,
            rotation_policy: rotation::RotationPolicyType::Hourly,
            analytics_enabled: false,
            buffer_size: 5000,
            flush_interval_ms: 10000,
        };
        assert_eq!(config.level, Level::Debug);
        assert_eq!(config.format, LogFormat::Text);
        assert!(!config.analytics_enabled);
    }

    #[test]
    fn test_log_entry_creation() {
        let entry = LogEntry::new(
            Level::Info,
            "Test message".to_string(),
            "test::module".to_string(),
        );
        assert_eq!(entry.level, Level::Info);
        assert_eq!(entry.message, "Test message");
        assert_eq!(entry.target, "test::module");
    }

    #[test]
    fn test_log_entry_with_context() {
        let entry = LogEntry::new(
            Level::Warn,
            "Warning occurred".to_string(),
            "app::service".to_string(),
        )
        .with_context("user_id".to_string(), "123".to_string())
        .with_context("action".to_string(), "login".to_string());

        assert_eq!(entry.context.get("user_id"), Some(&"123".to_string()));
        assert_eq!(entry.context.get("action"), Some(&"login".to_string()));
    }

    #[test]
    fn test_logger_creation() {
        let logger = Logger::new(LoggingConfig::default());
        assert_eq!(logger.get_level(), Level::Info);
        assert_eq!(logger.get_entries().len(), 0);
    }

    #[test]
    fn test_logger_default() {
        let logger = Logger::default();
        assert_eq!(logger.get_level(), Level::Info);
    }

    #[test]
    fn test_logger_log_entry() {
        let logger = Logger::new(LoggingConfig::default());
        let entry = LogEntry::new(
            Level::Info,
            "Test log".to_string(),
            "test".to_string(),
        );
        logger.log(entry);

        assert_eq!(logger.get_entries().len(), 1);
    }

    #[test]
    fn test_logger_multiple_entries() {
        let logger = Logger::new(LoggingConfig::default());
        for i in 0..10 {
            let entry = LogEntry::new(
                Level::Info,
                format!("Log message {}", i),
                "test".to_string(),
            );
            logger.log(entry);
        }

        assert_eq!(logger.get_entries().len(), 10);
    }

    #[test]
    fn test_logger_level_filtering() {
        let logger = Logger::new(LoggingConfig::default());

        logger.log(LogEntry::new(Level::Debug, "Debug".to_string(), "test".to_string()));
        logger.log(LogEntry::new(Level::Info, "Info".to_string(), "test".to_string()));
        logger.log(LogEntry::new(Level::Warn, "Warn".to_string(), "test".to_string()));

        // Default is Info level, so Debug should not be logged
        let entries = logger.get_entries();
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().all(|e| e.level != Level::Debug));
    }

    #[test]
    fn test_logger_set_level() {
        let logger = Logger::new(LoggingConfig::default());

        logger.log(LogEntry::new(Level::Debug, "Debug".to_string(), "test".to_string()));
        assert_eq!(logger.get_entries().len(), 0);

        logger.set_level(Level::Debug);
        logger.log(LogEntry::new(Level::Debug, "Debug".to_string(), "test".to_string()));
        assert_eq!(logger.get_entries().len(), 1);
    }

    #[test]
    fn test_logger_clear() {
        let logger = Logger::new(LoggingConfig::default());
        for i in 0..5 {
            logger.log(LogEntry::new(
                Level::Info,
                format!("Log {}", i),
                "test".to_string(),
            ));
        }

        assert_eq!(logger.get_entries().len(), 5);
        logger.clear();
        assert_eq!(logger.get_entries().len(), 0);
    }

    #[test]
    fn test_logger_buffer_overflow() {
        let mut config = LoggingConfig::default();
        config.buffer_size = 5;
        let logger = Logger::new(config);

        for i in 0..10 {
            logger.log(LogEntry::new(
                Level::Info,
                format!("Log {}", i),
                "test".to_string(),
            ));
        }

        assert_eq!(logger.get_entries().len(), 5);
    }

    #[test]
    fn test_logger_clone() {
        let logger = Logger::new(LoggingConfig::default());
        logger.log(LogEntry::new(Level::Info, "Test".to_string(), "test".to_string()));

        let cloned = logger.clone();
        assert_eq!(cloned.get_entries().len(), 1);
    }

    #[test]
    fn test_logger_level_error() {
        let logger = Logger::new(LoggingConfig::default());
        logger.set_level(Level::Error);

        logger.log(LogEntry::new(Level::Info, "Info".to_string(), "test".to_string()));
        logger.log(LogEntry::new(Level::Error, "Error".to_string(), "test".to_string()));

        let entries = logger.get_entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].level, Level::Error);
    }

    #[test]
    fn test_logger_analytics() {
        let logger = Logger::new(LoggingConfig::default());

        logger.log(LogEntry::new(Level::Info, "Info 1".to_string(), "test".to_string()));
        logger.log(LogEntry::new(Level::Info, "Info 2".to_string(), "test".to_string()));
        logger.log(LogEntry::new(Level::Warn, "Warn 1".to_string(), "test".to_string()));

        let stats = logger.get_analytics();
        assert_eq!(stats.total_entries, 3);
    }
}
