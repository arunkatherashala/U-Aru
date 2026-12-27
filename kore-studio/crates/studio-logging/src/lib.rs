//! Studio Logging - Comprehensive logging system for KORE Studio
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
        
        if !entry.level.should_log(&config.level) {
            return;
        }

        if config.analytics_enabled {
            self.analytics.record_entry(&entry);
        }

        let mut entries = self.entries.write();
        entries.push(entry);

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

    #[test] fn test_config_default() { let c = LoggingConfig::default(); assert_eq!(c.level, Level::Info); }
    #[test] fn test_config_custom() { let c = LoggingConfig { level: Level::Debug, format: LogFormat::Text, rotation_policy: rotation::RotationPolicyType::Hourly, analytics_enabled: false, buffer_size: 5000, flush_interval_ms: 10000 }; assert_eq!(c.level, Level::Debug); }
    #[test] fn test_entry_creation() { let e = LogEntry::new(Level::Info, "Test".to_string(), "test::m".to_string()); assert_eq!(e.level, Level::Info); }
    #[test] fn test_entry_with_context() { let e = LogEntry::new(Level::Warn, "Warning".to_string(), "app::s".to_string()).with_context("uid".to_string(), "123".to_string()); assert_eq!(e.context.get("uid"), Some(&"123".to_string())); }
    #[test] fn test_logger_creation() { let l = Logger::new(LoggingConfig::default()); assert_eq!(l.get_level(), Level::Info); }
    #[test] fn test_logger_default() { let l = Logger::default(); assert_eq!(l.get_level(), Level::Info); }
    #[test] fn test_logger_log_entry() { let l = Logger::new(LoggingConfig::default()); l.log(LogEntry::new(Level::Info, "Test".to_string(), "test".to_string())); assert_eq!(l.get_entries().len(), 1); }
    #[test] fn test_logger_multiple_entries() { let l = Logger::new(LoggingConfig::default()); for i in 0..10 { l.log(LogEntry::new(Level::Info, format!("Log {}", i), "test".to_string())); } assert_eq!(l.get_entries().len(), 10); }
    #[test] fn test_logger_level_filtering() { let l = Logger::new(LoggingConfig::default()); l.log(LogEntry::new(Level::Debug, "Debug".to_string(), "test".to_string())); l.log(LogEntry::new(Level::Info, "Info".to_string(), "test".to_string())); assert_eq!(l.get_entries().len(), 1); }
    #[test] fn test_logger_set_level() { let l = Logger::new(LoggingConfig::default()); l.log(LogEntry::new(Level::Debug, "Debug".to_string(), "test".to_string())); assert_eq!(l.get_entries().len(), 0); l.set_level(Level::Debug); l.log(LogEntry::new(Level::Debug, "Debug".to_string(), "test".to_string())); assert_eq!(l.get_entries().len(), 1); }
    #[test] fn test_logger_clear() { let l = Logger::new(LoggingConfig::default()); for _ in 0..5 { l.log(LogEntry::new(Level::Info, "Log".to_string(), "test".to_string())); } l.clear(); assert_eq!(l.get_entries().len(), 0); }
    #[test] fn test_logger_buffer_overflow() { let mut c = LoggingConfig::default(); c.buffer_size = 5; let l = Logger::new(c); for i in 0..10 { l.log(LogEntry::new(Level::Info, format!("Log {}", i), "test".to_string())); } assert_eq!(l.get_entries().len(), 5); }
    #[test] fn test_logger_clone() { let l = Logger::new(LoggingConfig::default()); l.log(LogEntry::new(Level::Info, "Test".to_string(), "test".to_string())); let c = l.clone(); assert_eq!(c.get_entries().len(), 1); }
    #[test] fn test_logger_level_error() { let l = Logger::new(LoggingConfig::default()); l.set_level(Level::Error); l.log(LogEntry::new(Level::Info, "Info".to_string(), "test".to_string())); l.log(LogEntry::new(Level::Error, "Error".to_string(), "test".to_string())); assert_eq!(l.get_entries().len(), 1); }
    #[test] fn test_logger_analytics() { let l = Logger::new(LoggingConfig::default()); l.log(LogEntry::new(Level::Info, "I1".to_string(), "test".to_string())); l.log(LogEntry::new(Level::Info, "I2".to_string(), "test".to_string())); l.log(LogEntry::new(Level::Warn, "W1".to_string(), "test".to_string())); assert_eq!(l.get_analytics().total_entries, 3); }
}
