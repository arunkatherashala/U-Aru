//! Error reporting and formatting.

use crate::StudioError;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ReportLevel {
    Debug = 0,
    Info = 1,
    Warning = 2,
    Error = 3,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReportFormat {
    Human,
    Json,
    Compact,
    Detailed,
}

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

    pub fn with_context(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.context.insert(key.into(), value.into());
        self
    }

    pub fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.suggestions.push(suggestion.into());
        self
    }

    pub fn format(&self, format: ReportFormat) -> String {
        match format {
            ReportFormat::Human => {
                let mut out = format!("[{}] {} - {}\n", self.level, self.message, self.error);
                if !self.context.is_empty() {
                    out.push_str("Context:\n");
                    for (k, v) in &self.context {
                        out.push_str(&format!("  {}: {}\n", k, v));
                    }
                }
                if !self.suggestions.is_empty() {
                    out.push_str("Suggestions:\n");
                    for (i, s) in self.suggestions.iter().enumerate() {
                        out.push_str(&format!("  {}. {}\n", i + 1, s));
                    }
                }
                out
            },
            ReportFormat::Json => serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string()),
            ReportFormat::Compact => format!("[{}] {}: {}", self.level, self.message, self.error),
            ReportFormat::Detailed => format!("REPORT\nLevel: {}\nMessage: {}\nError: {}\n", self.level, self.message, self.error),
        }
    }
}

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

fn chrono_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => format!("{}", duration.as_secs()),
        Err(_) => "unknown".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_1() { assert_eq!(ReportLevel::Debug.to_string(), "DEBUG"); }
    #[test]
    fn test_2() { assert_eq!(ReportLevel::Critical.to_string(), "CRITICAL"); }
    #[test]
    fn test_3() { assert!(ReportLevel::Debug < ReportLevel::Critical); }
    #[test]
    fn test_4() { let r = ErrorReport::new(ReportLevel::Error, "Test", "Error"); assert_eq!(r.level, ReportLevel::Error); }
    #[test]
    fn test_5() { let r = ErrorReport::new(ReportLevel::Error, "T", "E").with_context("file", "test.txt"); assert_eq!(r.context.get("file"), Some(&"test.txt".to_string())); }
    #[test]
    fn test_6() { let r = ErrorReport::new(ReportLevel::Error, "T", "E").with_suggestion("Restart").with_suggestion("Log"); assert_eq!(r.suggestions.len(), 2); }
    #[test]
    fn test_7() { let r = ErrorReport::new(ReportLevel::Error, "M", "E"); let f = r.format(ReportFormat::Human); assert!(f.contains("ERROR")); }
    #[test]
    fn test_8() { let r = ErrorReport::new(ReportLevel::Warning, "M", "E"); assert_eq!(r.format(ReportFormat::Compact), "[WARN] M: E"); }
    #[test]
    fn test_9() { let r = ErrorReport::new(ReportLevel::Error, "T", "E"); let f = r.format(ReportFormat::Json); assert!(f.contains("\"level\"")); }
    #[test]
    fn test_10() { let r = ErrorReport::new(ReportLevel::Critical, "T", "E").with_context("file", "test.txt").with_suggestion("Restart"); let f = r.format(ReportFormat::Detailed); assert!(f.contains("REPORT")); }
    #[test]
    fn test_11() { let rep = ErrorReporter::new(); assert_eq!(rep.min_level, ReportLevel::Debug); assert_eq!(rep.report_count(), 0); }
    #[test]
    fn test_12() { let rep = ErrorReporter::new().with_min_level(ReportLevel::Warning); assert_eq!(rep.min_level, ReportLevel::Warning); }
    #[test]
    fn test_13() { let rep = ErrorReporter::new().with_format(ReportFormat::Json); assert_eq!(rep.format, ReportFormat::Json); }
    #[test]
    fn test_14() { let mut rep = ErrorReporter::new(); let e = StudioError::critical("test"); let r = rep.report(&e); assert_eq!(r.level, ReportLevel::Critical); assert_eq!(rep.report_count(), 1); }
    #[test]
    fn test_15() { let mut rep = ErrorReporter::new(); rep.report_with_level(ReportLevel::Warning, "T", "W"); assert_eq!(rep.report_count(), 1); }
    #[test]
    fn test_16() { let mut rep = ErrorReporter::new(); rep.report_with_level(ReportLevel::Error, "E1", "E"); rep.report_with_level(ReportLevel::Warning, "W", "W"); rep.report_with_level(ReportLevel::Error, "E2", "E"); assert_eq!(rep.get_reports_at_level(ReportLevel::Error).len(), 2); }
    #[test]
    fn test_17() { let mut rep = ErrorReporter::new(); rep.report_with_level(ReportLevel::Warning, "W", "W"); rep.report_with_level(ReportLevel::Critical, "C", "C"); assert_eq!(rep.get_reports_above_level(ReportLevel::Warning).len(), 2); }
    #[test]
    fn test_18() { let mut rep = ErrorReporter::new(); rep.report_with_level(ReportLevel::Error, "E", "E"); assert_eq!(rep.report_count(), 1); rep.clear_reports(); assert_eq!(rep.report_count(), 0); }
    #[test]
    fn test_19() { let mut rep = ErrorReporter::new(); rep.report_with_level(ReportLevel::Warning, "W", "W"); assert!(!rep.has_critical()); rep.report_with_level(ReportLevel::Critical, "C", "C"); assert!(rep.has_critical()); }
    #[test]
    fn test_20() { let mut rep = ErrorReporter::new(); rep.report_with_level(ReportLevel::Warning, "W", "W"); assert!(!rep.has_errors()); rep.report_with_level(ReportLevel::Error, "E", "E"); assert!(rep.has_errors()); }
    #[test]
    fn test_21() { let mut rep = ErrorReporter::new().with_format(ReportFormat::Compact); rep.report_with_level(ReportLevel::Error, "E1", "E1"); rep.report_with_level(ReportLevel::Warning, "W1", "W1"); let f = rep.format_all(); assert!(f.contains("ERROR")); assert!(f.contains("WARN")); }
    #[test]
    fn test_22() { let r = ErrorReport::new(ReportLevel::Error, "T", "E").with_context("key", "value"); let json = serde_json::to_string(&r).unwrap(); let d: ErrorReport = serde_json::from_str(&json).unwrap(); assert_eq!(d.message, r.message); }
    #[test]
    fn test_23() { let rep = ErrorReporter::default(); assert_eq!(rep.format, ReportFormat::Human); }
    #[test]
    fn test_24() { let r = ErrorReport::new(ReportLevel::Warning, "T", "E"); assert_eq!(r.format(ReportFormat::Compact), "[WARN] T: E"); }
    #[test]
    fn test_25() { let mut rep = ErrorReporter::new(); rep.report_with_level(ReportLevel::Info, "I", "Info"); rep.report_with_level(ReportLevel::Warning, "W", "Warning"); rep.report_with_level(ReportLevel::Critical, "C", "Critical"); assert_eq!(rep.get_reports_above_level(ReportLevel::Warning).len(), 2); }
}
