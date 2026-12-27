//! Log formatting module with multiple output formats
use crate::{Level, LogEntry};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LogFormat {
    Text,
    Json,
    Compact,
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
        if self.include_timestamp { output.push_str(&format!(" {} ", entry.timestamp.format("%Y-%m-%d %H:%M:%S"))); }
        else { output.push(' '); }
        if self.include_target { output.push_str(&format!("[{}] ", entry.target)); }
        output.push_str(&entry.message);
        if self.include_context && !entry.context.is_empty() {
            output.push_str(" {");
            let ctx_str = entry.context.iter().map(|(k, v)| format!("{}={}", k, v)).collect::<Vec<_>>().join(", ");
            output.push_str(&ctx_str);
            output.push('}');
        }
        output
    }

    fn format_json(&self, entry: &LogEntry) -> String {
        let mut obj = serde_json::json!({"level": entry.level.name(), "message": entry.message});
        if self.include_timestamp { obj["timestamp"] = serde_json::json!(entry.timestamp.to_rfc3339()); }
        if self.include_target { obj["target"] = serde_json::json!(entry.target); }
        if self.include_context && !entry.context.is_empty() { obj["context"] = serde_json::to_value(&entry.context).unwrap_or_default(); }
        serde_json::to_string(&obj).unwrap_or_else(|_| String::new())
    }

    fn format_compact(&self, entry: &LogEntry) -> String {
        format!("{} {} {}", entry.timestamp.format("%H:%M:%S"), entry.level.name(), entry.message)
    }

    fn format_detailed(&self, entry: &LogEntry) -> String {
        let mut output = String::new();
        output.push_str(&format!("Timestamp: {}\n", entry.timestamp.to_rfc3339()));
        output.push_str(&format!("Level: {}\n", entry.level.name()));
        output.push_str(&format!("Target: {}\n", entry.target));
        output.push_str(&format!("Message: {}\n", entry.message));
        if !entry.context.is_empty() {
            output.push_str("Context:\n");
            for (k, v) in &entry.context { output.push_str(&format!("  {}: {}\n", k, v)); }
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

    #[test] fn test_log_format_names() { assert_eq!(LogFormat::Text.name(), "text"); }
    #[test] fn test_log_format_from_string() { assert_eq!(LogFormat::from_string("text"), Some(LogFormat::Text)); }
    #[test] fn test_log_format_from_string_case() { assert_eq!(LogFormat::from_string("TEXT"), Some(LogFormat::Text)); }
    #[test] fn test_log_format_display() { assert_eq!(LogFormat::Text.to_string(), "text"); }
    #[test] fn test_log_format_default() { assert_eq!(LogFormat::default(), LogFormat::Json); }
    #[test] fn test_formatter_creation() { let f = Formatter::new(LogFormat::Text); assert_eq!(f.format, LogFormat::Text); }
    #[test] fn test_formatter_with_target() { let f = Formatter::new(LogFormat::Text).with_target(false); assert!(!f.include_target); }
    #[test] fn test_formatter_with_timestamp() { let f = Formatter::new(LogFormat::Text).with_timestamp(false); assert!(!f.include_timestamp); }
    #[test] fn test_formatter_with_context() { let f = Formatter::new(LogFormat::Text).with_context(false); assert!(!f.include_context); }
    #[test] fn test_format_text() { let e = LogEntry::new(Level::Info, "Test".to_string(), "test".to_string()); let f = Formatter::new(LogFormat::Text); let o = f.format(&e); assert!(o.contains("INFO")); }
    #[test] fn test_format_text_no_target() { let e = LogEntry::new(Level::Info, "Test".to_string(), "test".to_string()); let f = Formatter::new(LogFormat::Text).with_target(false); let o = f.format(&e); assert!(!o.contains("test")); }
    #[test] fn test_format_json() { let e = LogEntry::new(Level::Info, "Test".to_string(), "test".to_string()); let f = Formatter::new(LogFormat::Json); let o = f.format(&e); let j: serde_json::Value = serde_json::from_str(&o).unwrap(); assert_eq!(j["level"], "INFO"); }
    #[test] fn test_format_compact() { let e = LogEntry::new(Level::Info, "Test".to_string(), "test".to_string()); let f = Formatter::new(LogFormat::Compact); let o = f.format(&e); assert!(o.contains("INFO")); }
    #[test] fn test_format_detailed() { let e = LogEntry::new(Level::Info, "Test".to_string(), "test".to_string()); let f = Formatter::new(LogFormat::Detailed); let o = f.format(&e); assert!(o.contains("Level: INFO")); }
    #[test] fn test_formatter_clone() { let f = Formatter::new(LogFormat::Text).with_target(false); let c = f.clone(); assert!(!c.include_target); }
    #[test] fn test_formatter_default() { let f = Formatter::default(); assert_eq!(f.format, LogFormat::Json); }
    #[test] fn test_format_all_formats() { let e = LogEntry::new(Level::Info, "M".to_string(), "t".to_string()); for fmt in [LogFormat::Text, LogFormat::Json, LogFormat::Compact, LogFormat::Detailed] { let f = Formatter::new(fmt); let o = f.format(&e); assert!(!o.is_empty()); } }
    #[test] fn test_format_debug_level() { let e = LogEntry::new(Level::Debug, "D".to_string(), "d".to_string()); let f = Formatter::new(LogFormat::Text); let o = f.format(&e); assert!(o.contains("DEBUG")); }
}
