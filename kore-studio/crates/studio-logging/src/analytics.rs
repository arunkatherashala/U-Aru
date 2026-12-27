//! Logging analytics and statistics module
//!
//! Provides comprehensive analysis and statistics collection for logs.

use crate::{Level, LogEntry};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use parking_lot::RwLock;

/// Statistics for logged entries
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogStatistics {
    pub total_entries: u64,
    pub level_counts: HashMap<String, u64>,
    pub target_counts: HashMap<String, u64>,
    pub average_message_length: f64,
    pub unique_targets: u64,
}

impl LogStatistics {
    pub fn new() -> Self {
        LogStatistics {
            total_entries: 0,
            level_counts: HashMap::new(),
            target_counts: HashMap::new(),
            average_message_length: 0.0,
            unique_targets: 0,
        }
    }
}

impl Default for LogStatistics {
    fn default() -> Self {
        Self::new()
    }
}

/// Advanced analytics for logging patterns
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogAnalytics {
    statistics: Arc<RwLock<LogStatistics>>,
    entries_buffer: Arc<Mutex<Vec<LogEntry>>>,
    level_sequences: Arc<RwLock<Vec<Level>>>,
}

impl LogAnalytics {
    pub fn new() -> Self {
        LogAnalytics {
            statistics: Arc::new(RwLock::new(LogStatistics::new())),
            entries_buffer: Arc::new(Mutex::new(Vec::new())),
            level_sequences: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Record a log entry and update statistics
    pub fn record_entry(&self, entry: &LogEntry) {
        // Store entry in buffer
        if let Ok(mut buffer) = self.entries_buffer.lock() {
            buffer.push(entry.clone());
        }

        // Update statistics
        let mut stats = self.statistics.write();
        stats.total_entries += 1;

        let level_name = entry.level.name().to_string();
        *stats.level_counts.entry(level_name).or_insert(0) += 1;

        *stats.target_counts.entry(entry.target.clone()).or_insert(0) += 1;
        stats.unique_targets = stats.target_counts.len() as u64;

        // Update average message length
        let total_length: usize = self
            .entries_buffer
            .lock()
            .ok()
            .map(|buf| buf.iter().map(|e| e.message.len()).sum())
            .unwrap_or(0);
        stats.average_message_length = if stats.total_entries > 0 {
            total_length as f64 / stats.total_entries as f64
        } else {
            0.0
        };

        // Record level sequence
        if let Ok(mut sequences) = self.level_sequences.write() {
            sequences.push(entry.level);
        }
    }

    /// Get current statistics
    pub fn get_statistics(&self) -> LogStatistics {
        self.statistics.read().clone()
    }

    /// Get count for a specific level
    pub fn get_level_count(&self, level: &Level) -> u64 {
        self.statistics
            .read()
            .level_counts
            .get(level.name())
            .copied()
            .unwrap_or(0)
    }

    /// Get count for a specific target
    pub fn get_target_count(&self, target: &str) -> u64 {
        self.statistics
            .read()
            .target_counts
            .get(target)
            .copied()
            .unwrap_or(0)
    }

    /// Get most common level
    pub fn get_most_common_level(&self) -> Option<String> {
        let stats = self.statistics.read();
        stats
            .level_counts
            .iter()
            .max_by_key(|(_, count)| *count)
            .map(|(level, _)| level.clone())
    }

    /// Get most common target
    pub fn get_most_common_target(&self) -> Option<String> {
        let stats = self.statistics.read();
        stats
            .target_counts
            .iter()
            .max_by_key(|(_, count)| *count)
            .map(|(target, _)| target.clone())
    }

    /// Get all buffered entries
    pub fn get_entries(&self) -> Vec<LogEntry> {
        self.entries_buffer
            .lock()
            .ok()
            .map(|buf| buf.clone())
            .unwrap_or_default()
    }

    /// Get entries for a specific level
    pub fn get_entries_by_level(&self, level: Level) -> Vec<LogEntry> {
        self.entries_buffer
            .lock()
            .ok()
            .map(|buf| {
                buf.iter()
                    .filter(|e| e.level == level)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Get entries for a specific target
    pub fn get_entries_by_target(&self, target: &str) -> Vec<LogEntry> {
        self.entries_buffer
            .lock()
            .ok()
            .map(|buf| {
                buf.iter()
                    .filter(|e| e.target == target)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Clear all analytics data
    pub fn clear(&self) {
        self.statistics.write().total_entries = 0;
        self.statistics.write().level_counts.clear();
        self.statistics.write().target_counts.clear();
        self.statistics.write().unique_targets = 0;
        self.entries_buffer.lock().ok().map(|mut buf| buf.clear());
        self.level_sequences.write().clear();
    }

    /// Get level transition frequency (how often levels change)
    pub fn get_level_transitions(&self) -> u64 {
        let sequences = self.level_sequences.read();
        if sequences.len() < 2 {
            return 0;
        }

        let mut transitions = 0;
        for i in 1..sequences.len() {
            if sequences[i] != sequences[i - 1] {
                transitions += 1;
            }
        }
        transitions
    }

    /// Get error rate (ratio of error/fatal to total)
    pub fn get_error_rate(&self) -> f64 {
        let stats = self.statistics.read();
        if stats.total_entries == 0 {
            return 0.0;
        }

        let error_count = stats.level_counts.get("ERROR").unwrap_or(&0)
            + stats.level_counts.get("FATAL").unwrap_or(&0);
        error_count as f64 / stats.total_entries as f64
    }

    /// Get summary report
    pub fn get_summary_report(&self) -> String {
        let stats = self.statistics.read();
        let mut report = String::new();

        report.push_str(&format!("=== Logging Statistics ===\n"));
        report.push_str(&format!("Total Entries: {}\n", stats.total_entries));
        report.push_str(&format!("Unique Targets: {}\n", stats.unique_targets));
        report.push_str(&format!("Average Message Length: {:.2}\n", stats.average_message_length));

        report.push_str("\nLevel Distribution:\n");
        for (level, count) in &stats.level_counts {
            report.push_str(&format!("  {}: {}\n", level, count));
        }

        report
    }
}

impl Default for LogAnalytics {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for LogAnalytics {
    fn clone(&self) -> Self {
        LogAnalytics {
            statistics: Arc::clone(&self.statistics),
            entries_buffer: Arc::clone(&self.entries_buffer),
            level_sequences: Arc::clone(&self.level_sequences),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_entry(level: Level, target: &str, message: &str) -> LogEntry {
        LogEntry::new(level, message.to_string(), target.to_string())
    }

    #[test]
    fn test_log_statistics_creation() {
        let stats = LogStatistics::new();
        assert_eq!(stats.total_entries, 0);
        assert_eq!(stats.level_counts.len(), 0);
        assert_eq!(stats.target_counts.len(), 0);
    }

    #[test]
    fn test_log_statistics_default() {
        let stats = LogStatistics::default();
        assert_eq!(stats.total_entries, 0);
    }

    #[test]
    fn test_log_analytics_creation() {
        let analytics = LogAnalytics::new();
        let stats = analytics.get_statistics();
        assert_eq!(stats.total_entries, 0);
    }

    #[test]
    fn test_log_analytics_default() {
        let analytics = LogAnalytics::default();
        let stats = analytics.get_statistics();
        assert_eq!(stats.total_entries, 0);
    }

    #[test]
    fn test_record_single_entry() {
        let analytics = LogAnalytics::new();
        let entry = create_test_entry(Level::Info, "test", "Test message");

        analytics.record_entry(&entry);

        let stats = analytics.get_statistics();
        assert_eq!(stats.total_entries, 1);
    }

    #[test]
    fn test_record_multiple_entries() {
        let analytics = LogAnalytics::new();

        for i in 0..10 {
            let entry = create_test_entry(Level::Info, "test", &format!("Message {}", i));
            analytics.record_entry(&entry);
        }

        let stats = analytics.get_statistics();
        assert_eq!(stats.total_entries, 10);
    }

    #[test]
    fn test_level_counts() {
        let analytics = LogAnalytics::new();

        analytics.record_entry(&create_test_entry(Level::Info, "test", "Info 1"));
        analytics.record_entry(&create_test_entry(Level::Info, "test", "Info 2"));
        analytics.record_entry(&create_test_entry(Level::Warn, "test", "Warn 1"));
        analytics.record_entry(&create_test_entry(Level::Error, "test", "Error 1"));

        let stats = analytics.get_statistics();
        assert_eq!(stats.level_counts.get("INFO"), Some(&2));
        assert_eq!(stats.level_counts.get("WARN"), Some(&1));
        assert_eq!(stats.level_counts.get("ERROR"), Some(&1));
    }

    #[test]
    fn test_target_counts() {
        let analytics = LogAnalytics::new();

        analytics.record_entry(&create_test_entry(Level::Info, "module1", "Msg 1"));
        analytics.record_entry(&create_test_entry(Level::Info, "module1", "Msg 2"));
        analytics.record_entry(&create_test_entry(Level::Info, "module2", "Msg 3"));

        let stats = analytics.get_statistics();
        assert_eq!(stats.target_counts.get("module1"), Some(&2));
        assert_eq!(stats.target_counts.get("module2"), Some(&1));
        assert_eq!(stats.unique_targets, 2);
    }

    #[test]
    fn test_average_message_length() {
        let analytics = LogAnalytics::new();

        analytics.record_entry(&create_test_entry(Level::Info, "test", "12345"));
        analytics.record_entry(&create_test_entry(Level::Info, "test", "1234567890"));

        let stats = analytics.get_statistics();
        let expected_avg = (5.0 + 10.0) / 2.0;
        assert!((stats.average_message_length - expected_avg).abs() < 0.01);
    }

    #[test]
    fn test_get_level_count() {
        let analytics = LogAnalytics::new();

        analytics.record_entry(&create_test_entry(Level::Debug, "test", "Debug"));
        analytics.record_entry(&create_test_entry(Level::Debug, "test", "Debug"));
        analytics.record_entry(&create_test_entry(Level::Debug, "test", "Debug"));

        assert_eq!(analytics.get_level_count(&Level::Debug), 3);
        assert_eq!(analytics.get_level_count(&Level::Info), 0);
    }

    #[test]
    fn test_get_target_count() {
        let analytics = LogAnalytics::new();

        analytics.record_entry(&create_test_entry(Level::Info, "auth", "Login"));
        analytics.record_entry(&create_test_entry(Level::Info, "auth", "Logout"));

        assert_eq!(analytics.get_target_count("auth"), 2);
        assert_eq!(analytics.get_target_count("unknown"), 0);
    }

    #[test]
    fn test_get_most_common_level() {
        let analytics = LogAnalytics::new();

        analytics.record_entry(&create_test_entry(Level::Info, "test", "Info 1"));
        analytics.record_entry(&create_test_entry(Level::Info, "test", "Info 2"));
        analytics.record_entry(&create_test_entry(Level::Info, "test", "Info 3"));
        analytics.record_entry(&create_test_entry(Level::Warn, "test", "Warn 1"));

        assert_eq!(analytics.get_most_common_level(), Some("INFO".to_string()));
    }

    #[test]
    fn test_get_most_common_target() {
        let analytics = LogAnalytics::new();

        analytics.record_entry(&create_test_entry(Level::Info, "moduleA", "Msg 1"));
        analytics.record_entry(&create_test_entry(Level::Info, "moduleA", "Msg 2"));
        analytics.record_entry(&create_test_entry(Level::Info, "moduleA", "Msg 3"));
        analytics.record_entry(&create_test_entry(Level::Info, "moduleB", "Msg 4"));

        assert_eq!(analytics.get_most_common_target(), Some("moduleA".to_string()));
    }

    #[test]
    fn test_get_entries() {
        let analytics = LogAnalytics::new();

        analytics.record_entry(&create_test_entry(Level::Info, "test", "Message 1"));
        analytics.record_entry(&create_test_entry(Level::Info, "test", "Message 2"));

        let entries = analytics.get_entries();
        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn test_get_entries_by_level() {
        let analytics = LogAnalytics::new();

        analytics.record_entry(&create_test_entry(Level::Info, "test", "Info 1"));
        analytics.record_entry(&create_test_entry(Level::Info, "test", "Info 2"));
        analytics.record_entry(&create_test_entry(Level::Warn, "test", "Warn 1"));

        let info_entries = analytics.get_entries_by_level(Level::Info);
        assert_eq!(info_entries.len(), 2);

        let warn_entries = analytics.get_entries_by_level(Level::Warn);
        assert_eq!(warn_entries.len(), 1);
    }

    #[test]
    fn test_get_entries_by_target() {
        let analytics = LogAnalytics::new();

        analytics.record_entry(&create_test_entry(Level::Info, "auth", "Auth 1"));
        analytics.record_entry(&create_test_entry(Level::Info, "auth", "Auth 2"));
        analytics.record_entry(&create_test_entry(Level::Info, "render", "Render 1"));

        let auth_entries = analytics.get_entries_by_target("auth");
        assert_eq!(auth_entries.len(), 2);

        let render_entries = analytics.get_entries_by_target("render");
        assert_eq!(render_entries.len(), 1);
    }

    #[test]
    fn test_clear() {
        let analytics = LogAnalytics::new();

        analytics.record_entry(&create_test_entry(Level::Info, "test", "Message"));
        assert_eq!(analytics.get_statistics().total_entries, 1);

        analytics.clear();
        assert_eq!(analytics.get_statistics().total_entries, 0);
    }

    #[test]
    fn test_level_transitions() {
        let analytics = LogAnalytics::new();

        analytics.record_entry(&create_test_entry(Level::Info, "test", "Info"));
        analytics.record_entry(&create_test_entry(Level::Info, "test", "Info"));
        analytics.record_entry(&create_test_entry(Level::Warn, "test", "Warn"));
        analytics.record_entry(&create_test_entry(Level::Warn, "test", "Warn"));
        analytics.record_entry(&create_test_entry(Level::Error, "test", "Error"));

        // Should have 2 transitions: Info->Warn, Warn->Error
        assert_eq!(analytics.get_level_transitions(), 2);
    }

    #[test]
    fn test_error_rate() {
        let analytics = LogAnalytics::new();

        analytics.record_entry(&create_test_entry(Level::Info, "test", "Info"));
        analytics.record_entry(&create_test_entry(Level::Info, "test", "Info"));
        analytics.record_entry(&create_test_entry(Level::Info, "test", "Info"));
        analytics.record_entry(&create_test_entry(Level::Error, "test", "Error"));

        let error_rate = analytics.get_error_rate();
        assert!((error_rate - 0.25).abs() < 0.01);
    }

    #[test]
    fn test_error_rate_zero() {
        let analytics = LogAnalytics::new();

        analytics.record_entry(&create_test_entry(Level::Info, "test", "Info"));
        analytics.record_entry(&create_test_entry(Level::Info, "test", "Info"));

        let error_rate = analytics.get_error_rate();
        assert_eq!(error_rate, 0.0);
    }

    #[test]
    fn test_summary_report() {
        let analytics = LogAnalytics::new();

        analytics.record_entry(&create_test_entry(Level::Info, "test", "Message"));

        let report = analytics.get_summary_report();
        assert!(report.contains("Logging Statistics"));
        assert!(report.contains("Total Entries"));
        assert!(report.contains("Level Distribution"));
    }

    #[test]
    fn test_analytics_clone() {
        let analytics = LogAnalytics::new();
        analytics.record_entry(&create_test_entry(Level::Info, "test", "Message"));

        let cloned = analytics.clone();
        let stats = cloned.get_statistics();
        assert_eq!(stats.total_entries, 1);
    }

    #[test]
    fn test_mixed_levels_and_targets() {
        let analytics = LogAnalytics::new();

        for target in &["auth", "render", "physics"] {
            for level in &[Level::Debug, Level::Info, Level::Warn] {
                analytics.record_entry(&create_test_entry(*level, target, "Msg"));
            }
        }

        let stats = analytics.get_statistics();
        assert_eq!(stats.total_entries, 9);
        assert_eq!(stats.unique_targets, 3);
    }

    #[test]
    fn test_empty_analytics() {
        let analytics = LogAnalytics::new();

        assert_eq!(analytics.get_statistics().total_entries, 0);
        assert_eq!(analytics.get_entries().len(), 0);
        assert_eq!(analytics.get_level_transitions(), 0);
        assert_eq!(analytics.get_error_rate(), 0.0);
    }

    #[test]
    fn test_fatal_error_rate() {
        let analytics = LogAnalytics::new();

        analytics.record_entry(&create_test_entry(Level::Info, "test", "Info"));
        analytics.record_entry(&create_test_entry(Level::Fatal, "test", "Fatal"));

        let error_rate = analytics.get_error_rate();
        assert!((error_rate - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_all_levels_distribution() {
        let analytics = LogAnalytics::new();

        let levels = vec![
            Level::Trace, Level::Debug, Level::Info,
            Level::Warn, Level::Error, Level::Fatal
        ];

        for level in &levels {
            analytics.record_entry(&create_test_entry(*level, "test", "Msg"));
        }

        let stats = analytics.get_statistics();
        assert_eq!(stats.total_entries, 6);
        assert_eq!(stats.level_counts.len(), 6);
    }
}
