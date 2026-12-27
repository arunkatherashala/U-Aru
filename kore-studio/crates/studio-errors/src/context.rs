//! Error context management and information.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorContext {
    pub id: String,
    pub operation: String,
    pub timestamp: u64,
    pub metadata: HashMap<String, String>,
    pub stack_trace: Vec<String>,
    pub parent_context: Option<Box<ErrorContext>>,
}

impl ErrorContext {
    pub fn new(operation: impl Into<String>) -> Self {
        ErrorContext {
            id: generate_context_id(),
            operation: operation.into(),
            timestamp: get_timestamp(),
            metadata: HashMap::new(),
            stack_trace: Vec::new(),
            parent_context: None,
        }
    }

    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into()); self
    }

    pub fn with_stack_entry(mut self, entry: impl Into<String>) -> Self {
        self.stack_trace.push(entry.into()); self
    }

    pub fn with_parent(mut self, parent: ErrorContext) -> Self {
        self.parent_context = Some(Box::new(parent)); self
    }

    pub fn get_metadata(&self, key: &str) -> Option<&str> {
        self.metadata.get(key).map(|s| s.as_str())
    }

    pub fn get_all_metadata(&self) -> &HashMap<String, String> { &self.metadata }
    pub fn get_stack_trace(&self) -> &[String] { &self.stack_trace }
    pub fn has_parent(&self) -> bool { self.parent_context.is_some() }
    pub fn get_parent(&self) -> Option<&ErrorContext> { self.parent_context.as_ref().map(|b| b.as_ref()) }

    pub fn format(&self) -> String {
        let mut output = format!("Context ID: {}\nOperation: {}\nTimestamp: {}\n", self.id, self.operation, self.timestamp);
        if !self.metadata.is_empty() {
            output.push_str("Metadata:\n");
            for (key, value) in &self.metadata { output.push_str(&format!("  {}: {}\n", key, value)); }
        }
        if !self.stack_trace.is_empty() {
            output.push_str("Stack Trace:\n");
            for (i, entry) in self.stack_trace.iter().enumerate() { output.push_str(&format!("  {}: {}\n", i, entry)); }
        }
        output
    }
}

pub struct ErrorContextBuilder {
    operation: String,
    metadata: HashMap<String, String>,
    stack_trace: Vec<String>,
    parent_context: Option<ErrorContext>,
}

impl ErrorContextBuilder {
    pub fn new(operation: impl Into<String>) -> Self {
        ErrorContextBuilder {
            operation: operation.into(),
            metadata: HashMap::new(),
            stack_trace: Vec::new(),
            parent_context: None,
        }
    }

    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into()); self
    }

    pub fn with_stack_entry(mut self, entry: impl Into<String>) -> Self {
        self.stack_trace.push(entry.into()); self
    }

    pub fn with_parent(mut self, parent: ErrorContext) -> Self {
        self.parent_context = Some(parent); self
    }

    pub fn build(self) -> ErrorContext {
        let mut ctx = ErrorContext {
            id: generate_context_id(),
            operation: self.operation,
            timestamp: get_timestamp(),
            metadata: self.metadata,
            stack_trace: self.stack_trace,
            parent_context: self.parent_context.map(Box::new),
        };
        ctx.with_stack_entry("context_created")
    }
}

impl Default for ErrorContextBuilder {
    fn default() -> Self { ErrorContextBuilder::new("default_operation") }
}

fn generate_context_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => format!("ctx_{}", duration.as_nanos()),
        Err(_) => "ctx_unknown".to_string(),
    }
}

fn get_timestamp() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ctx_creation() { let c = ErrorContext::new("test"); assert_eq!(c.operation, "test"); assert!(!c.id.is_empty()); }
    #[test]
    fn test_ctx_metadata() { let c = ErrorContext::new("test").with_metadata("k1", "v1").with_metadata("k2", "v2"); assert_eq!(c.get_metadata("k1"), Some("v1")); }
    #[test]
    fn test_ctx_stack() { let c = ErrorContext::new("test").with_stack_entry("a").with_stack_entry("b"); assert_eq!(c.get_stack_trace().len(), 2); }
    #[test]
    fn test_ctx_parent() { let p = ErrorContext::new("parent"); let c = ErrorContext::new("child").with_parent(p.clone()); assert!(c.has_parent()); assert_eq!(c.get_parent().unwrap().operation, "parent"); }
    #[test]
    fn test_ctx_format() { let c = ErrorContext::new("test").with_metadata("key", "value").with_stack_entry("entry"); let f = c.format(); assert!(f.contains("Operation: test")); assert!(f.contains("key: value")); }
    #[test]
    fn test_ctx_metadata_all() { let c = ErrorContext::new("test").with_metadata("a", "1").with_metadata("b", "2"); assert_eq!(c.get_all_metadata().len(), 2); }
    #[test]
    fn test_builder() { let c = ErrorContextBuilder::new("builder_test").with_metadata("key", "value").with_stack_entry("entry").build(); assert_eq!(c.operation, "builder_test"); }
    #[test]
    fn test_builder_parent() { let p = ErrorContext::new("parent"); let c = ErrorContextBuilder::new("child").with_parent(p.clone()).build(); assert!(c.has_parent()); }
    #[test]
    fn test_builder_default() { let c = ErrorContextBuilder::default().build(); assert_eq!(c.operation, "default_operation"); }
    #[test]
    fn test_ctx_nested() { let root = ErrorContext::new("root"); let mid = ErrorContext::new("mid").with_parent(root.clone()); let leaf = ErrorContext::new("leaf").with_parent(mid.clone()); assert_eq!(leaf.get_parent().unwrap().operation, "mid"); }
    #[test]
    fn test_ctx_serialization() { let c = ErrorContext::new("test").with_metadata("key", "value"); let json = serde_json::to_string(&c).unwrap(); let d: ErrorContext = serde_json::from_str(&json).unwrap(); assert_eq!(d.operation, c.operation); }
    #[test]
    fn test_ctx_id_unique() { let c1 = ErrorContext::new("test1"); let c2 = ErrorContext::new("test2"); assert_ne!(c1.id, c2.id); }
    #[test]
    fn test_ctx_timestamp() { let c1 = ErrorContext::new("test1"); let c2 = ErrorContext::new("test2"); assert!(c2.timestamp >= c1.timestamp); }
    #[test]
    fn test_ctx_no_metadata() { let c = ErrorContext::new("test"); assert_eq!(c.get_metadata("nonexistent"), None); }
    #[test]
    fn test_ctx_empty_stack() { let c = ErrorContext::new("test"); assert_eq!(c.get_stack_trace().len(), 0); }
    #[test]
    fn test_builder_multiple() { let c = ErrorContextBuilder::new("test").with_stack_entry("a").with_stack_entry("b").with_stack_entry("c").build(); assert!(c.get_stack_trace().len() >= 3); }
    #[test]
    fn test_ctx_clone() { let c1 = ErrorContext::new("test").with_metadata("key", "value"); let c2 = c1.clone(); assert_eq!(c1.operation, c2.operation); }
    #[test]
    fn test_id_format() { let id = generate_context_id(); assert!(id.starts_with("ctx_")); }
    #[test]
    fn test_timestamp_nonzero() { let ts = get_timestamp(); assert!(ts > 0); }
}
