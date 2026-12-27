//! Logging analytics and statistics
use crate::{Level, LogEntry};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use parking_lot::RwLock;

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
    fn default() -> Self { Self::new() }
}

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

    pub fn record_entry(&self, entry: &LogEntry) {
        if let Ok(mut buffer) = self.entries_buffer.lock() {
            buffer.push(entry.clone());
        }

        let mut stats = self.statistics.write();
        stats.total_entries += 1;

        let level_name = entry.level.name().to_string();
        *stats.level_counts.entry(level_name).or_insert(0) += 1;

        *stats.target_counts.entry(entry.target.clone()).or_insert(0) += 1;
        stats.unique_targets = stats.target_counts.len() as u64;

        let total_length: usize = self.entries_buffer.lock().ok()
            .map(|buf| buf.iter().map(|e| e.message.len()).sum()).unwrap_or(0);
        stats.average_message_length = if stats.total_entries > 0 {
            total_length as f64 / stats.total_entries as f64
        } else { 0.0 };

        if let Ok(mut sequences) = self.level_sequences.write() {
            sequences.push(entry.level);
        }
    }

    pub fn get_statistics(&self) -> LogStatistics { self.statistics.read().clone() }
    pub fn get_level_count(&self, level: &Level) -> u64 {
        self.statistics.read().level_counts.get(level.name()).copied().unwrap_or(0)
    }
    pub fn get_target_count(&self, target: &str) -> u64 {
        self.statistics.read().target_counts.get(target).copied().unwrap_or(0)
    }
    pub fn get_most_common_level(&self) -> Option<String> {
        let stats = self.statistics.read();
        stats.level_counts.iter().max_by_key(|(_, count)| *count).map(|(level, _)| level.clone())
    }
    pub fn get_most_common_target(&self) -> Option<String> {
        let stats = self.statistics.read();
        stats.target_counts.iter().max_by_key(|(_, count)| *count).map(|(target, _)| target.clone())
    }
    pub fn get_entries(&self) -> Vec<LogEntry> {
        self.entries_buffer.lock().ok().map(|buf| buf.clone()).unwrap_or_default()
    }
    pub fn get_entries_by_level(&self, level: Level) -> Vec<LogEntry> {
        self.entries_buffer.lock().ok().map(|buf| {
            buf.iter().filter(|e| e.level == level).cloned().collect()
        }).unwrap_or_default()
    }
    pub fn get_entries_by_target(&self, target: &str) -> Vec<LogEntry> {
        self.entries_buffer.lock().ok().map(|buf| {
            buf.iter().filter(|e| e.target == target).cloned().collect()
        }).unwrap_or_default()
    }
    pub fn clear(&self) {
        self.statistics.write().total_entries = 0;
        self.statistics.write().level_counts.clear();
        self.statistics.write().target_counts.clear();
        self.statistics.write().unique_targets = 0;
        self.entries_buffer.lock().ok().map(|mut buf| buf.clear());
        self.level_sequences.write().clear();
    }
    pub fn get_level_transitions(&self) -> u64 {
        let sequences = self.level_sequences.read();
        if sequences.len() < 2 { return 0; }
        let mut transitions = 0;
        for i in 1..sequences.len() {
            if sequences[i] != sequences[i-1] { transitions += 1; }
        }
        transitions
    }
    pub fn get_error_rate(&self) -> f64 {
        let stats = self.statistics.read();
        if stats.total_entries == 0 { return 0.0; }
        let error_count = stats.level_counts.get("ERROR").unwrap_or(&0) + stats.level_counts.get("FATAL").unwrap_or(&0);
        error_count as f64 / stats.total_entries as f64
    }
    pub fn get_summary_report(&self) -> String {
        let stats = self.statistics.read();
        let mut report = String::new();
        report.push_str(&format!("=== Logging Statistics ===\nTotal Entries: {}\nUnique Targets: {}\nAverage Message Length: {:.2}\n",
            stats.total_entries, stats.unique_targets, stats.average_message_length));
        report.push_str("\nLevel Distribution:\n");
        for (level, count) in &stats.level_counts {
            report.push_str(&format!("  {}: {}\n", level, count));
        }
        report
    }
}

impl Default for LogAnalytics {
    fn default() -> Self { Self::new() }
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

    fn create_entry(level: Level, target: &str, message: &str) -> LogEntry {
        LogEntry::new(level, message.to_string(), target.to_string())
    }

    #[test] fn test_log_statistics_creation() { let s = LogStatistics::new(); assert_eq!(s.total_entries, 0); }
    #[test] fn test_log_statistics_default() { let s = LogStatistics::default(); assert_eq!(s.total_entries, 0); }
    #[test] fn test_log_analytics_creation() { let a = LogAnalytics::new(); let s = a.get_statistics(); assert_eq!(s.total_entries, 0); }
    #[test] fn test_log_analytics_default() { let a = LogAnalytics::default(); let s = a.get_statistics(); assert_eq!(s.total_entries, 0); }
    #[test] fn test_record_single_entry() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "test", "M")); assert_eq!(a.get_statistics().total_entries, 1); }
    #[test] fn test_record_multiple_entries() { let a = LogAnalytics::new(); for i in 0..10 { a.record_entry(&create_entry(Level::Info, "test", &format!("M{}", i))); } assert_eq!(a.get_statistics().total_entries, 10); }
    #[test] fn test_level_counts() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "t", "I1")); a.record_entry(&create_entry(Level::Info, "t", "I2")); a.record_entry(&create_entry(Level::Warn, "t", "W1")); let s = a.get_statistics(); assert_eq!(s.level_counts.get("INFO"), Some(&2)); }
    #[test] fn test_target_counts() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "m1", "M")); a.record_entry(&create_entry(Level::Info, "m1", "M")); a.record_entry(&create_entry(Level::Info, "m2", "M")); let s = a.get_statistics(); assert_eq!(s.target_counts.get("m1"), Some(&2)); }
    #[test] fn test_average_message_length() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "t", "12345")); a.record_entry(&create_entry(Level::Info, "t", "1234567890")); let s = a.get_statistics(); assert!((s.average_message_length - 7.5).abs() < 0.1); }
    #[test] fn test_get_level_count() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Debug, "t", "D")); a.record_entry(&create_entry(Level::Debug, "t", "D")); a.record_entry(&create_entry(Level::Debug, "t", "D")); assert_eq!(a.get_level_count(&Level::Debug), 3); }
    #[test] fn test_get_target_count() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "auth", "L")); a.record_entry(&create_entry(Level::Info, "auth", "L")); assert_eq!(a.get_target_count("auth"), 2); }
    #[test] fn test_get_most_common_level() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "t", "I1")); a.record_entry(&create_entry(Level::Info, "t", "I2")); a.record_entry(&create_entry(Level::Info, "t", "I3")); a.record_entry(&create_entry(Level::Warn, "t", "W1")); assert_eq!(a.get_most_common_level(), Some("INFO".to_string())); }
    #[test] fn test_get_most_common_target() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "mA", "M")); a.record_entry(&create_entry(Level::Info, "mA", "M")); a.record_entry(&create_entry(Level::Info, "mA", "M")); a.record_entry(&create_entry(Level::Info, "mB", "M")); assert_eq!(a.get_most_common_target(), Some("mA".to_string())); }
    #[test] fn test_get_entries() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "t", "M1")); a.record_entry(&create_entry(Level::Info, "t", "M2")); assert_eq!(a.get_entries().len(), 2); }
    #[test] fn test_get_entries_by_level() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "t", "I")); a.record_entry(&create_entry(Level::Info, "t", "I")); a.record_entry(&create_entry(Level::Warn, "t", "W")); assert_eq!(a.get_entries_by_level(Level::Info).len(), 2); }
    #[test] fn test_get_entries_by_target() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "auth", "A")); a.record_entry(&create_entry(Level::Info, "auth", "A")); a.record_entry(&create_entry(Level::Info, "render", "R")); assert_eq!(a.get_entries_by_target("auth").len(), 2); }
    #[test] fn test_clear() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "t", "M")); assert_eq!(a.get_statistics().total_entries, 1); a.clear(); assert_eq!(a.get_statistics().total_entries, 0); }
    #[test] fn test_level_transitions() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "t", "I")); a.record_entry(&create_entry(Level::Info, "t", "I")); a.record_entry(&create_entry(Level::Warn, "t", "W")); a.record_entry(&create_entry(Level::Warn, "t", "W")); a.record_entry(&create_entry(Level::Error, "t", "E")); assert_eq!(a.get_level_transitions(), 2); }
    #[test] fn test_error_rate() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "t", "I")); a.record_entry(&create_entry(Level::Info, "t", "I")); a.record_entry(&create_entry(Level::Info, "t", "I")); a.record_entry(&create_entry(Level::Error, "t", "E")); assert!((a.get_error_rate() - 0.25).abs() < 0.01); }
    #[test] fn test_error_rate_zero() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "t", "I")); a.record_entry(&create_entry(Level::Info, "t", "I")); assert_eq!(a.get_error_rate(), 0.0); }
    #[test] fn test_summary_report() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "t", "M")); let r = a.get_summary_report(); assert!(r.contains("Logging Statistics")); }
    #[test] fn test_analytics_clone() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "t", "M")); let c = a.clone(); assert_eq!(c.get_statistics().total_entries, 1); }
    #[test] fn test_mixed_levels_and_targets() { let a = LogAnalytics::new(); for target in &["auth", "render", "physics"] { for level in &[Level::Debug, Level::Info, Level::Warn] { a.record_entry(&create_entry(*level, target, "M")); } } assert_eq!(a.get_statistics().total_entries, 9); }
    #[test] fn test_empty_analytics() { let a = LogAnalytics::new(); assert_eq!(a.get_statistics().total_entries, 0); assert_eq!(a.get_level_transitions(), 0); assert_eq!(a.get_error_rate(), 0.0); }
    #[test] fn test_fatal_error_rate() { let a = LogAnalytics::new(); a.record_entry(&create_entry(Level::Info, "t", "I")); a.record_entry(&create_entry(Level::Fatal, "t", "F")); assert!((a.get_error_rate() - 0.5).abs() < 0.01); }
    #[test] fn test_all_levels_distribution() { let a = LogAnalytics::new(); let levels = vec![Level::Trace, Level::Debug, Level::Info, Level::Warn, Level::Error, Level::Fatal]; for level in &levels { a.record_entry(&create_entry(*level, "t", "M")); } assert_eq!(a.get_statistics().total_entries, 6); }
}
