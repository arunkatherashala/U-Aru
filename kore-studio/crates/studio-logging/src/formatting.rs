//! Log formatting and output formatting module
//!
//! Provides flexible log formatting options and formatting utilities.

use crate::{Level, LogEntry};
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};

/// Log format enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LogFormat {
    /// Plain text format
    Text,
    /// JSON format
    Json,
    /// Compact format
    Compact,
    /// Detailed format with all fields
    Detailed,
}

impl LogFormat {
    pub fn name(&self) -> &'static str {
        match self {
            LogFormat::Text => "text",
            LogFormat::Json => "json",
            LogFormat::Compact => "compact",
            LogFormat::Detailed => "detailed",
        }
    }

    pub fn from_string(s: &str) -> Option<LogFormat> {
        match s.to_lowercase().as_str() {
            "text" | "plain" => Some(LogFormat::Text),
            "json" => Some(LogFormat::Json),
            "compact" => Some(LogFormat::Compact),
            "detailed" | "full" => Some(LogFormat::Detailed),
            _ => None,
        }
    }
}

impl Default for LogFormat {
    fn default() -> Self {
        LogFormat::Json
    }
}

impl std::fmt::Display for LogFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

/// Formatter for converting log entries to strings
pub struct Formatter {
    format: LogFormat,
    include_target: bool,
    include_timestamp: bool,
    include_context: bool,
}

impl Formatter {
    pub fn new(format: LogFormat) -> Self {
        Formatter {
            format,
            include_target: true,
            include_timestamp: true,
            include_context: true,
        }
    }

    pub fn with_target(mut self, include: bool) -> Self {
        self.include_target = include;
        self
    }

    pub fn with_timestamp(mut self, include: bool) -> Self {
        self.include_timestamp = include;
        self
    }

    pub fn with_context(mut self, include: bool) -> Self {
        self.include_context = include;
        self
    }

    /// Format a log entry as a string
    pub fn format(&self, entry: &LogEntry) -> String {
        match self.format {
            LogFormat::Text => self.format_text(entry),
            LogFormat::Json => self.format_json(entry),
            LogFormat::Compact => self.format_compact(entry),
            LogFormat::Detailed => self.format_detailed(entry),
        }
    }

    fn format_text(&self, entry: &LogEntry) -> String {
        let mut output = format!("[{}]", entry.level.name());

        if self.include_timestamp {
            output.push_str(&format!(" {} ", entry.timestamp.format("%Y-%m-%d %H:%M:%S")));
        } else {
            output.push(' ');
        }

        if self.include_target {
            output.push_str(&format!("[{}] ", entry.target));
        }

        output.push_str(&entry.message);

        if self.include_context && !entry.context.is_empty() {
            output.push_str(" {");
            let context_str = entry
                .context
                .iter()
                .map(|(k, v)| format!("{}={}", k, v))
                .collect::<Vec<_>>()
                .join(", ");
            output.push_str(&context_str);
            output.push('}');
        }

        output
    }

    fn format_json(&self, entry: &LogEntry) -> String {
        let mut obj = serde_json::json!({
            "level": entry.level.name(),
            "message": entry.message,
        });

        if self.include_timestamp {
            obj["timestamp"] = serde_json::json!(entry.timestamp.to_rfc3339());
        }

        if self.include_target {
            obj["target"] = serde_json::json!(entry.target);
        }

        if self.include_context && !entry.context.is_empty() {
            obj["context"] = serde_json::to_value(&entry.context).unwrap_or_default();
        }

        serde_json::to_string(&obj).unwrap_or_else(|_| String::new())
    }

    fn format_compact(&self, entry: &LogEntry) -> String {
        format!(
            "{} {} {}",
            entry.timestamp.format("%H:%M:%S"),
            entry.level.name(),
            entry.message
        )
    }

    fn format_detailed(&self, entry: &LogEntry) -> String {
        let mut output = String::new();
        output.push_str(&format!("Timestamp: {}\n", entry.timestamp.to_rfc3339()));
        output.push_str(&format!("Level: {}\n", entry.level.name()));
        output.push_str(&format!("Target: {}\n", entry.target));
        output.push_str(&format!("Message: {}\n", entry.message));

        if !entry.context.is_empty() {
            output.push_str("Context:\n");
            for (k, v) in &entry.context {
                output.push_str(&format!("  {}: {}\n", k, v));
            }
        }

        output
    }
}

impl Default for Formatter {
    fn default() -> Self {
        Formatter::new(LogFormat::default())
    }
}

impl Clone for Formatter {
    fn clone(&self) -> Self {
        Formatter {
            format: self.format,
            include_target: self.include_target,
            include_timestamp: self.include_timestamp,
            include_context: self.include_context,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn create_test_entry() -> LogEntry {
        let mut entry = LogEntry::new(
            Level::Info,
            "Test message".to_string(),
            "test::module".to_string(),
        );
        entry.context.insert("key1".to_string(), "value1".to_string());
        entry
    }

    #[test]
    fn test_log_format_names() {
        assert_eq!(LogFormat::Text.name(), "text");
        assert_eq!(LogFormat::Json.name(), "json");
        assert_eq!(LogFormat::Compact.name(), "compact");
        assert_eq!(LogFormat::Detailed.name(), "detailed");
    }

    #[test]
    fn test_log_format_from_string() {
        assert_eq!(LogFormat::from_string("text"), Some(LogFormat::Text));
        assert_eq!(LogFormat::from_string("json"), Some(LogFormat::Json));
        assert_eq!(LogFormat::from_string("compact"), Some(LogFormat::Compact));
        assert_eq!(LogFormat::from_string("detailed"), Some(LogFormat::Detailed));
        assert_eq!(LogFormat::from_string("invalid"), None);
    }

    #[test]
    fn test_log_format_from_string_case_insensitive() {
        assert_eq!(LogFormat::from_string("TEXT"), Some(LogFormat::Text));
        assert_eq!(LogFormat::from_string("JSON"), Some(LogFormat::Json));
    }

    #[test]
    fn test_log_format_display() {
        assert_eq!(LogFormat::Text.to_string(), "text");
        assert_eq!(LogFormat::Json.to_string(), "json");
    }

    #[test]
    fn test_log_format_default() {
        assert_eq!(LogFormat::default(), LogFormat::Json);
    }

    #[test]
    fn test_formatter_creation() {
        let formatter = Formatter::new(LogFormat::Text);
        assert_eq!(formatter.format, LogFormat::Text);
        assert!(formatter.include_target);
        assert!(formatter.include_timestamp);
        assert!(formatter.include_context);
    }

    #[test]
    fn test_formatter_with_target() {
        let formatter = Formatter::new(LogFormat::Text).with_target(false);
        assert!(!formatter.include_target);
    }

    #[test]
    fn test_formatter_with_timestamp() {
        let formatter = Formatter::new(LogFormat::Text).with_timestamp(false);
        assert!(!formatter.include_timestamp);
    }

    #[test]
    fn test_formatter_with_context() {
        let formatter = Formatter::new(LogFormat::Text).with_context(false);
        assert!(!formatter.include_context);
    }

    #[test]
    fn test_format_text() {
        let entry = create_test_entry();
        let formatter = Formatter::new(LogFormat::Text);
        let output = formatter.format(&entry);

        assert!(output.contains("INFO"));
        assert!(output.contains("Test message"));
        assert!(output.contains("test::module"));
    }

    #[test]
    fn test_format_text_without_target() {
        let entry = create_test_entry();
        let formatter = Formatter::new(LogFormat::Text).with_target(false);
        let output = formatter.format(&entry);

        assert!(output.contains("INFO"));
        assert!(output.contains("Test message"));
        assert!(!output.contains("test::module"));
    }

    #[test]
    fn test_format_json() {
        let entry = create_test_entry();
        let formatter = Formatter::new(LogFormat::Json);
        let output = formatter.format(&entry);

        assert!(output.contains("INFO"));
        assert!(output.contains("Test message"));
        let json: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(json["level"], "INFO");
        assert_eq!(json["message"], "Test message");
    }

    #[test]
    fn test_format_json_without_context() {
        let entry = create_test_entry();
        let formatter = Formatter::new(LogFormat::Json).with_context(false);
        let output = formatter.format(&entry);

        let json: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert!(!json.get("context").is_some() || json["context"].is_null());
    }

    #[test]
    fn test_format_compact() {
        let entry = create_test_entry();
        let formatter = Formatter::new(LogFormat::Compact);
        let output = formatter.format(&entry);

        assert!(output.contains("INFO"));
        assert!(output.contains("Test message"));
    }

    #[test]
    fn test_format_detailed() {
        let entry = create_test_entry();
        let formatter = Formatter::new(LogFormat::Detailed);
        let output = formatter.format(&entry);

        assert!(output.contains("Timestamp:"));
        assert!(output.contains("Level: INFO"));
        assert!(output.contains("Target: test::module"));
        assert!(output.contains("Message: Test message"));
        assert!(output.contains("Context:"));
        assert!(output.contains("key1: value1"));
    }

    #[test]
    fn test_formatter_clone() {
        let formatter = Formatter::new(LogFormat::Text).with_target(false);
        let cloned = formatter.clone();

        assert_eq!(cloned.format, LogFormat::Text);
        assert!(!cloned.include_target);
    }

    #[test]
    fn test_formatter_default() {
        let formatter = Formatter::default();
        assert_eq!(formatter.format, LogFormat::Json);
    }

    #[test]
    fn test_format_with_multiple_context_entries() {
        let mut entry = LogEntry::new(
            Level::Warn,
            "Warning".to_string(),
            "app".to_string(),
        );
        entry.context.insert("user_id".to_string(), "123".to_string());
        entry.context.insert("action".to_string(), "login".to_string());

        let formatter = Formatter::new(LogFormat::Text);
        let output = formatter.format(&entry);

        assert!(output.contains("user_id=123"));
        assert!(output.contains("action=login"));
    }

    #[test]
    fn test_format_without_context_data() {
        let entry = LogEntry::new(
            Level::Error,
            "Error occurred".to_string(),
            "error_handler".to_string(),
        );

        let formatter = Formatter::new(LogFormat::Text);
        let output = formatter.format(&entry);

        assert!(!output.contains("{"));
        assert!(output.contains("Error occurred"));
    }

    #[test]
    fn test_format_json_with_all_fields() {
        let entry = create_test_entry();
        let formatter = Formatter::new(LogFormat::Json);
        let output = formatter.format(&entry);

        let json: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert!(json.get("timestamp").is_some());
        assert!(json.get("target").is_some());
        assert!(json.get("context").is_some());
    }

    #[test]
    fn test_format_debug_level() {
        let entry = LogEntry::new(
            Level::Debug,
            "Debug info".to_string(),
            "debug".to_string(),
        );
        let formatter = Formatter::new(LogFormat::Text);
        let output = formatter.format(&entry);

        assert!(output.contains("DEBUG"));
    }

    #[test]
    fn test_format_fatal_level() {
        let entry = LogEntry::new(
            Level::Fatal,
            "Fatal error".to_string(),
            "critical".to_string(),
        );
        let formatter = Formatter::new(LogFormat::Text);
        let output = formatter.format(&entry);

        assert!(output.contains("FATAL"));
    }

    #[test]
    fn test_formatter_all_formats() {
        let entry = create_test_entry();

        let formats = vec![
            LogFormat::Text,
            LogFormat::Json,
            LogFormat::Compact,
            LogFormat::Detailed,
        ];

        for format in formats {
            let formatter = Formatter::new(format);
            let output = formatter.format(&entry);
            assert!(!output.is_empty());
        }
    }

    #[test]
    fn test_format_compact_includes_time() {
        let entry = create_test_entry();
        let formatter = Formatter::new(LogFormat::Compact);
        let output = formatter.format(&entry);

        // Should contain time format HH:MM:SS
        let parts: Vec<&str> = output.split(':').collect();
        assert!(parts.len() >= 3); // At least HH:MM:SS
    }

    #[test]
    fn test_format_detailed_multiline() {
        let entry = create_test_entry();
        let formatter = Formatter::new(LogFormat::Detailed);
        let output = formatter.format(&entry);

        let lines: Vec<&str> = output.lines().collect();
        assert!(lines.len() > 1);
    }
}
