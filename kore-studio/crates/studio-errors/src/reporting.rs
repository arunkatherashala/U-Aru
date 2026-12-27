//! Error reporting and formatting utilities.
//!
//! This module provides error reporting functionality with support for different
//! report formats, severity levels, and detailed error information.

use crate::StudioError;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Error report severity levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ReportLevel {
    /// Debug level - development information
    Debug = 0,
    /// Info level - general information
    Info = 1,
    /// Warning level - something that should be addressed
    Warning = 2,
    /// Error level - an error occurred
    Error = 3,
    /// Critical level - a critical error occurred
    Critical = 4,
}

impl fmt::Display for ReportLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReportLevel::Debug => write!(f, "DEBUG"),
            ReportLevel::Info => write!(f, "INFO"),
            ReportLevel::Warning => write!(f, "WARN"),
            ReportLevel::Error => write!(f, "ERROR"),
            ReportLevel::Critical => write!(f, "CRITICAL"),
        }
    }
}

/// Format for error reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReportFormat {
    /// Human-readable format
    Human,
    /// JSON format
    Json,
    /// Compact format
    Compact,
    /// Detailed format with stack information
    Detailed,
}

/// A structured error report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorReport {
    pub level: ReportLevel,
    pub message: String,
    pub error: String,
    pub timestamp: String,
    pub context: std::collections::HashMap<String, String>,
    pub suggestions: Vec<String>,
}

impl ErrorReport {
    pub fn new(level: ReportLevel, message: impl Into<String>, error: impl Into<String>) -> Self {
        ErrorReport {
            level,
            message: message.into(),
            error: error.into(),
            timestamp: chrono_now(),
            context: std::collections::HashMap::new(),
            suggestions: Vec::new(),
        }
    }

    /// Add context information to the report.
    pub fn with_context(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.context.insert(key.into(), value.into());
        self
    }

    /// Add a suggestion to the report.
    pub fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.suggestions.push(suggestion.into());
        self
    }

    /// Format the report according to the specified format.
    pub fn format(&self, format: ReportFormat) -> String {
        match format {
            ReportFormat::Human => self.format_human(),
            ReportFormat::Json => self.format_json(),
            ReportFormat::Compact => self.format_compact(),
            ReportFormat::Detailed => self.format_detailed(),
        }
    }

    fn format_human(&self) -> String {
        let mut output = format!(
            "[{}] {} - {}\n",
            self.level, self.message, self.error
        );

        if !self.context.is_empty() {
            output.push_str("Context:\n");
            for (key, value) in &self.context {
                output.push_str(&format!("  {}: {}\n", key, value));
            }
        }

        if !self.suggestions.is_empty() {
            output.push_str("Suggestions:\n");
            for (i, suggestion) in self.suggestions.iter().enumerate() {
                output.push_str(&format!("  {}. {}\n", i + 1, suggestion));
            }
        }

        output
    }

    fn format_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string())
    }

    fn format_compact(&self) -> String {
        format!("[{}] {}: {}", self.level, self.message, self.error)
    }

    fn format_detailed(&self) -> String {
        let mut output = format!(
            "================================================================================\n\
             ERROR REPORT\n\
             ================================================================================\n\
             Level:       {}\n\
             Timestamp:   {}\n\
             Message:     {}\n\
             Error:       {}\n\
             ================================================================================\n",
            self.level, self.timestamp, self.message, self.error
        );

        if !self.context.is_empty() {
            output.push_str("CONTEXT\n");
            output.push_str("================================================================================\n");
            for (key, value) in &self.context {
                output.push_str(&format!("{}: {}\n", key, value));
            }
            output.push_str("================================================================================\n");
        }

        if !self.suggestions.is_empty() {
            output.push_str("SUGGESTIONS\n");
            output.push_str("================================================================================\n");
            for (i, suggestion) in self.suggestions.iter().enumerate() {
                output.push_str(&format!("{}. {}\n", i + 1, suggestion));
            }
            output.push_str("================================================================================\n");
        }

        output
    }
}

/// Error reporter for generating and managing error reports.
pub struct ErrorReporter {
    min_level: ReportLevel,
    format: ReportFormat,
    reports: Vec<ErrorReport>,
}

impl Default for ErrorReporter {
    fn default() -> Self {
        ErrorReporter {
            min_level: ReportLevel::Debug,
            format: ReportFormat::Human,
            reports: Vec::new(),
        }
    }
}

impl ErrorReporter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_min_level(mut self, level: ReportLevel) -> Self {
        self.min_level = level;
        self
    }

    pub fn with_format(mut self, format: ReportFormat) -> Self {
        self.format = format;
        self
    }

    pub fn report(&mut self, error: &StudioError) -> ErrorReport {
        let level = match error {
            StudioError::Critical { .. } => ReportLevel::Critical,
            StudioError::Warning { .. } => ReportLevel::Warning,
            _ => ReportLevel::Error,
        };

        let report = ErrorReport::new(level, "Studio Error", error.to_string());
        self.reports.push(report.clone());
        report
    }

    pub fn report_with_level(
        &mut self,
        level: ReportLevel,
        message: impl Into<String>,
        error: impl Into<String>,
    ) -> ErrorReport {
        let report = ErrorReport::new(level, message, error);
        self.reports.push(report.clone());
        report
    }

    pub fn get_reports(&self) -> &[ErrorReport] {
        &self.reports
    }

    pub fn get_reports_at_level(&self, level: ReportLevel) -> Vec<&ErrorReport> {
        self.reports.iter().filter(|r| r.level == level).collect()
    }

    pub fn get_reports_above_level(&self, level: ReportLevel) -> Vec<&ErrorReport> {
        self.reports.iter().filter(|r| r.level >= level).collect()
    }

    pub fn clear_reports(&mut self) {
        self.reports.clear();
    }

    pub fn format_all(&self) -> String {
        self.reports
            .iter()
            .map(|r| r.format(self.format))
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn report_count(&self) -> usize {
        self.reports.len()
    }

    pub fn has_critical(&self) -> bool {
        self.reports.iter().any(|r| r.level == ReportLevel::Critical)
    }

    pub fn has_errors(&self) -> bool {
        self.reports.iter().any(|r| r.level >= ReportLevel::Error)
    }
}

/// Get current timestamp (simple version without external dependency)
fn chrono_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => {
            let secs = duration.as_secs();
            format!("{}", secs)
        }
        Err(_) => "unknown".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_report_level_display() {
        assert_eq!(ReportLevel::Debug.to_string(), "DEBUG");
        assert_eq!(ReportLevel::Info.to_string(), "INFO");
        assert_eq!(ReportLevel::Warning.to_string(), "WARN");
        assert_eq!(ReportLevel::Error.to_string(), "ERROR");
        assert_eq!(ReportLevel::Critical.to_string(), "CRITICAL");
    }

    #[test]
    fn test_report_level_ordering() {
        assert!(ReportLevel::Debug < ReportLevel::Info);
        assert!(ReportLevel::Info < ReportLevel::Warning);
        assert!(ReportLevel::Warning < ReportLevel::Error);
        assert!(ReportLevel::Error < ReportLevel::Critical);
    }

    #[test]
    fn test_error_report_creation() {
        let report = ErrorReport::new(ReportLevel::Error, "Test message", "Test error");
        assert_eq!(report.level, ReportLevel::Error);
        assert_eq!(report.message, "Test message");
        assert_eq!(report.error, "Test error");
    }

    #[test]
    fn test_error_report_with_context() {
        let report = ErrorReport::new(ReportLevel::Error, "Test", "Error")
            .with_context("file", "test.txt")
            .with_context("line", "42");

        assert_eq!(report.context.get("file"), Some(&"test.txt".to_string()));
        assert_eq!(report.context.get("line"), Some(&"42".to_string()));
    }

    #[test]
    fn test_error_report_with_suggestions() {
        let report = ErrorReport::new(ReportLevel::Error, "Test", "Error")
            .with_suggestion("Try restarting")
            .with_suggestion("Check the logs");

        assert_eq!(report.suggestions.len(), 2);
        assert_eq!(report.suggestions[0], "Try restarting");
        assert_eq!(report.suggestions[1], "Check the logs");
    }

    #[test]
    fn test_error_report_format_human() {
        let report = ErrorReport::new(ReportLevel::Error, "Test message", "Test error");
        let formatted = report.format(ReportFormat::Human);
        assert!(formatted.contains("ERROR"));
        assert!(formatted.contains("Test message"));
        assert!(formatted.contains("Test error"));
    }

    #[test]
    fn test_error_report_format_compact() {
        let report = ErrorReport::new(ReportLevel::Warning, "Test message", "Test error");
        let formatted = report.format(ReportFormat::Compact);
        assert_eq!(formatted, "[WARN] Test message: Test error");
    }

    #[test]
    fn test_error_report_format_json() {
        let report = ErrorReport::new(ReportLevel::Error, "Test", "Error");
        let formatted = report.format(ReportFormat::Json);
        assert!(formatted.contains("\"level\""));
        assert!(formatted.contains("\"Error\""));
    }

    #[test]
    fn test_error_report_format_detailed() {
        let report = ErrorReport::new(ReportLevel::Critical, "Test", "Error")
            .with_context("file", "test.txt")
            .with_suggestion("Restart");
        let formatted = report.format(ReportFormat::Detailed);
        assert!(formatted.contains("ERROR REPORT"));
        assert!(formatted.contains("CONTEXT"));
        assert!(formatted.contains("SUGGESTIONS"));
    }

    #[test]
    fn test_error_reporter_creation() {
        let reporter = ErrorReporter::new();
        assert_eq!(reporter.min_level, ReportLevel::Debug);
        assert_eq!(reporter.format, ReportFormat::Human);
        assert_eq!(reporter.report_count(), 0);
    }

    #[test]
    fn test_error_reporter_with_min_level() {
        let reporter = ErrorReporter::new().with_min_level(ReportLevel::Warning);
        assert_eq!(reporter.min_level, ReportLevel::Warning);
    }

    #[test]
    fn test_error_reporter_with_format() {
        let reporter = ErrorReporter::new().with_format(ReportFormat::Json);
        assert_eq!(reporter.format, ReportFormat::Json);
    }

    #[test]
    fn test_error_reporter_report() {
        let mut reporter = ErrorReporter::new();
        let error = StudioError::critical("test");
        let report = reporter.report(&error);
        assert_eq!(report.level, ReportLevel::Critical);
        assert_eq!(reporter.report_count(), 1);
    }

    #[test]
    fn test_error_reporter_report_with_level() {
        let mut reporter = ErrorReporter::new();
        reporter.report_with_level(ReportLevel::Warning, "Test", "Warning message");
        assert_eq!(reporter.report_count(), 1);
        assert_eq!(reporter.get_reports()[0].level, ReportLevel::Warning);
    }

    #[test]
    fn test_error_reporter_get_reports_at_level() {
        let mut reporter = ErrorReporter::new();
        reporter.report_with_level(ReportLevel::Error, "E1", "Error 1");
        reporter.report_with_level(ReportLevel::Warning, "W1", "Warning 1");
        reporter.report_with_level(ReportLevel::Error, "E2", "Error 2");

        let errors = reporter.get_reports_at_level(ReportLevel::Error);
        assert_eq!(errors.len(), 2);
    }

    #[test]
    fn test_error_reporter_get_reports_above_level() {
        let mut reporter = ErrorReporter::new();
        reporter.report_with_level(ReportLevel::Info, "I", "Info");
        reporter.report_with_level(ReportLevel::Warning, "W", "Warning");
        reporter.report_with_level(ReportLevel::Critical, "C", "Critical");

        let above_warning = reporter.get_reports_above_level(ReportLevel::Warning);
        assert_eq!(above_warning.len(), 2);
    }

    #[test]
    fn test_error_reporter_clear_reports() {
        let mut reporter = ErrorReporter::new();
        reporter.report_with_level(ReportLevel::Error, "E", "Error");
        assert_eq!(reporter.report_count(), 1);
        reporter.clear_reports();
        assert_eq!(reporter.report_count(), 0);
    }

    #[test]
    fn test_error_reporter_has_critical() {
        let mut reporter = ErrorReporter::new();
        reporter.report_with_level(ReportLevel::Warning, "W", "Warning");
        assert!(!reporter.has_critical());

        reporter.report_with_level(ReportLevel::Critical, "C", "Critical");
        assert!(reporter.has_critical());
    }

    #[test]
    fn test_error_reporter_has_errors() {
        let mut reporter = ErrorReporter::new();
        reporter.report_with_level(ReportLevel::Warning, "W", "Warning");
        assert!(!reporter.has_errors());

        reporter.report_with_level(ReportLevel::Error, "E", "Error");
        assert!(reporter.has_errors());
    }

    #[test]
    fn test_error_reporter_format_all() {
        let mut reporter = ErrorReporter::new().with_format(ReportFormat::Compact);
        reporter.report_with_level(ReportLevel::Error, "E1", "Error 1");
        reporter.report_with_level(ReportLevel::Warning, "W1", "Warning 1");

        let formatted = reporter.format_all();
        assert!(formatted.contains("ERROR"));
        assert!(formatted.contains("WARN"));
    }

    #[test]
    fn test_error_report_serialization() {
        let report = ErrorReport::new(ReportLevel::Error, "Test", "Error")
            .with_context("key", "value");
        let json = serde_json::to_string(&report).unwrap();
        let deserialized: ErrorReport = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.message, report.message);
    }
}
