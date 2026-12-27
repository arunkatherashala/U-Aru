//! Error context management and information.
//!
//! This module provides context information for errors, allowing rich contextual
//! details to be attached to error events for debugging and analysis.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Context information for errors.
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

    /// Add metadata to the context.
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    /// Add a stack trace entry.
    pub fn with_stack_entry(mut self, entry: impl Into<String>) -> Self {
        self.stack_trace.push(entry.into());
        self
    }

    /// Add a parent context.
    pub fn with_parent(mut self, parent: ErrorContext) -> Self {
        self.parent_context = Some(Box::new(parent));
        self
    }

    /// Get metadata value.
    pub fn get_metadata(&self, key: &str) -> Option<&str> {
        self.metadata.get(key).map(|s| s.as_str())
    }

    /// Get all metadata.
    pub fn get_all_metadata(&self) -> &HashMap<String, String> {
        &self.metadata
    }

    /// Get the stack trace.
    pub fn get_stack_trace(&self) -> &[String] {
        &self.stack_trace
    }

    /// Check if this context has a parent.
    pub fn has_parent(&self) -> bool {
        self.parent_context.is_some()
    }

    /// Get the parent context.
    pub fn get_parent(&self) -> Option<&ErrorContext> {
        self.parent_context.as_ref().map(|b| b.as_ref())
    }

    /// Format context as a readable string.
    pub fn format(&self) -> String {
        let mut output = format!(
            "Context ID: {}\nOperation: {}\nTimestamp: {}\n",
            self.id, self.operation, self.timestamp
        );

        if !self.metadata.is_empty() {
            output.push_str("Metadata:\n");
            for (key, value) in &self.metadata {
                output.push_str(&format!("  {}: {}\n", key, value));
            }
        }

        if !self.stack_trace.is_empty() {
            output.push_str("Stack Trace:\n");
            for (i, entry) in self.stack_trace.iter().enumerate() {
                output.push_str(&format!("  {}: {}\n", i, entry));
            }
        }

        output
    }
}

/// Builder for creating ErrorContext with a fluent API.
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
        self.metadata.insert(key.into(), value.into());
        self
    }

    pub fn with_stack_entry(mut self, entry: impl Into<String>) -> Self {
        self.stack_trace.push(entry.into());
        self
    }

    pub fn with_parent(mut self, parent: ErrorContext) -> Self {
        self.parent_context = Some(parent);
        self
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
    fn default() -> Self {
        ErrorContextBuilder::new("default_operation")
    }
}

/// Generate a unique context ID.
fn generate_context_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => format!("ctx_{}", duration.as_nanos()),
        Err(_) => "ctx_unknown".to_string(),
    }
}

/// Get current timestamp.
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
    fn test_error_context_creation() {
        let ctx = ErrorContext::new("test_operation");
        assert_eq!(ctx.operation, "test_operation");
        assert!(!ctx.id.is_empty());
        assert!(ctx.timestamp > 0);
    }

    #[test]
    fn test_error_context_with_metadata() {
        let ctx = ErrorContext::new("test")
            .with_metadata("key1", "value1")
            .with_metadata("key2", "value2");

        assert_eq!(ctx.get_metadata("key1"), Some("value1"));
        assert_eq!(ctx.get_metadata("key2"), Some("value2"));
        assert_eq!(ctx.get_metadata("missing"), None);
    }

    #[test]
    fn test_error_context_with_stack_entry() {
        let ctx = ErrorContext::new("test")
            .with_stack_entry("func_a")
            .with_stack_entry("func_b")
            .with_stack_entry("func_c");

        assert_eq!(ctx.get_stack_trace().len(), 3);
        assert_eq!(ctx.get_stack_trace()[0], "func_a");
    }

    #[test]
    fn test_error_context_with_parent() {
        let parent = ErrorContext::new("parent");
        let child = ErrorContext::new("child").with_parent(parent.clone());

        assert!(child.has_parent());
        assert_eq!(child.get_parent().unwrap().operation, "parent");
    }

    #[test]
    fn test_error_context_format() {
        let ctx = ErrorContext::new("test")
            .with_metadata("key", "value")
            .with_stack_entry("entry");

        let formatted = ctx.format();
        assert!(formatted.contains("Operation: test"));
        assert!(formatted.contains("key: value"));
        assert!(formatted.contains("entry"));
    }

    #[test]
    fn test_error_context_get_all_metadata() {
        let ctx = ErrorContext::new("test")
            .with_metadata("a", "1")
            .with_metadata("b", "2");

        let metadata = ctx.get_all_metadata();
        assert_eq!(metadata.len(), 2);
    }

    #[test]
    fn test_error_context_builder() {
        let ctx = ErrorContextBuilder::new("builder_test")
            .with_metadata("key", "value")
            .with_stack_entry("entry")
            .build();

        assert_eq!(ctx.operation, "builder_test");
        assert_eq!(ctx.get_metadata("key"), Some("value"));
        assert!(ctx.get_stack_trace().len() > 0);
    }

    #[test]
    fn test_error_context_builder_with_parent() {
        let parent = ErrorContext::new("parent");
        let ctx = ErrorContextBuilder::new("child")
            .with_parent(parent.clone())
            .build();

        assert!(ctx.has_parent());
        assert_eq!(ctx.get_parent().unwrap().operation, "parent");
    }

    #[test]
    fn test_error_context_builder_default() {
        let ctx = ErrorContextBuilder::default().build();
        assert_eq!(ctx.operation, "default_operation");
    }

    #[test]
    fn test_error_context_nested_parents() {
        let root = ErrorContext::new("root");
        let mid = ErrorContext::new("mid").with_parent(root.clone());
        let leaf = ErrorContext::new("leaf").with_parent(mid.clone());

        assert_eq!(leaf.get_parent().unwrap().operation, "mid");
        assert_eq!(
            leaf.get_parent()
                .unwrap()
                .get_parent()
                .unwrap()
                .operation,
            "root"
        );
    }

    #[test]
    fn test_error_context_serialization() {
        let ctx = ErrorContext::new("test")
            .with_metadata("key", "value");
        let json = serde_json::to_string(&ctx).unwrap();
        let deserialized: ErrorContext = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.operation, ctx.operation);
        assert_eq!(deserialized.get_metadata("key"), Some("value"));
    }

    #[test]
    fn test_error_context_id_uniqueness() {
        let ctx1 = ErrorContext::new("test1");
        let ctx2 = ErrorContext::new("test2");
        assert_ne!(ctx1.id, ctx2.id);
    }

    #[test]
    fn test_error_context_timestamp_increases() {
        let ctx1 = ErrorContext::new("test1");
        let ctx2 = ErrorContext::new("test2");
        assert!(ctx2.timestamp >= ctx1.timestamp);
    }

    #[test]
    fn test_error_context_metadata_not_found() {
        let ctx = ErrorContext::new("test");
        assert_eq!(ctx.get_metadata("nonexistent"), None);
    }

    #[test]
    fn test_error_context_empty_stack_trace() {
        let ctx = ErrorContext::new("test");
        assert_eq!(ctx.get_stack_trace().len(), 0);
    }

    #[test]
    fn test_error_context_builder_multiple_entries() {
        let ctx = ErrorContextBuilder::new("test")
            .with_stack_entry("a")
            .with_stack_entry("b")
            .with_stack_entry("c")
            .build();

        let trace = ctx.get_stack_trace();
        assert!(trace.len() >= 3);
        assert!(trace.contains(&"a".to_string()));
        assert!(trace.contains(&"b".to_string()));
    }

    #[test]
    fn test_error_context_clone() {
        let ctx1 = ErrorContext::new("test")
            .with_metadata("key", "value");
        let ctx2 = ctx1.clone();

        assert_eq!(ctx1.operation, ctx2.operation);
        assert_eq!(ctx1.get_metadata("key"), ctx2.get_metadata("key"));
    }

    #[test]
    fn test_generate_context_id_format() {
        let id = generate_context_id();
        assert!(id.starts_with("ctx_"));
    }

    #[test]
    fn test_get_timestamp_nonzero() {
        let ts = get_timestamp();
        assert!(ts > 0);
    }

    #[test]
    fn test_error_context_builder_fluent_chain() {
        let ctx = ErrorContextBuilder::new("op")
            .with_metadata("m1", "v1")
            .with_metadata("m2", "v2")
            .with_stack_entry("e1")
            .with_stack_entry("e2")
            .build();

        assert_eq!(ctx.operation, "op");
        assert_eq!(ctx.get_all_metadata().len(), 2);
        assert!(ctx.get_stack_trace().len() >= 2);
    }
}
